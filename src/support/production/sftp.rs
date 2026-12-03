use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use russh::client::{self, AuthResult};
use russh::keys::PublicKeyOrCertificate;
use russh_sftp::client::SftpSession;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::StatusCode;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::time::timeout;

use crate::models::ProductionDestination;

/// The bounded outcomes of a failed upload, by the stage the attempt reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SftpFailure {
    ConnectionFailed,
    HostKeyRejected,
    AuthFailed,
    TransferFailed,
}

impl SftpFailure {
    pub fn code(self) -> &'static str {
        match self {
            Self::ConnectionFailed => "CONNECTION_FAILED",
            Self::HostKeyRejected => "HOST_KEY_REJECTED",
            Self::AuthFailed => "AUTH_FAILED",
            Self::TransferFailed => "TRANSFER_FAILED",
        }
    }
}

/// Uploads one artifact: the pinned host key is verified before the password is sent (no
/// permissive fallback), the bytes go to `{name}.part`, an earlier final file is removed, then
/// the part file is renamed, so a hotfolder never sees a partial file. The destination's timeout
/// bounds the connection with authentication, the session opening, and every transfer step on its
/// own. Nothing about the server, the path, or the credentials is logged but the destination id.
pub async fn upload(destination: &ProductionDestination, file_name: &str, bytes: &[u8]) -> Result<(), SftpFailure> {
    let limit = Duration::from_secs(destination.timeout_seconds.max(1) as u64);
    let pinned = PinnedHostKey(destination.host_key_fingerprint.clone().unwrap_or_default());
    let config = Arc::new(client::Config {
        inactivity_timeout: Some(limit),
        ..client::Config::default()
    });
    let address = (
        destination.host.clone().unwrap_or_default(),
        destination.port.unwrap_or(22) as u16,
    );

    let handshake = async {
        let mut session = match client::connect(config, address, pinned).await {
            Ok(session) => session,
            Err(HostKeyError::Rejected) => return Err(SftpFailure::HostKeyRejected),
            Err(HostKeyError::Ssh(_)) => return Err(SftpFailure::ConnectionFailed),
        };
        let authenticated = session
            .authenticate_password(
                destination.username.clone().unwrap_or_default(),
                destination.secret.to_string(),
            )
            .await;
        match authenticated {
            Ok(AuthResult::Success) => Ok(session),
            _ => Err(SftpFailure::AuthFailed),
        }
    };
    let session = timeout(limit, handshake)
        .await
        .unwrap_or(Err(SftpFailure::ConnectionFailed))
        .inspect_err(|failure| log_failure(destination.id, *failure, "handshake"))?;

    let opened = timeout(limit, async {
        let channel = session.channel_open_session().await.ok()?;
        channel.request_subsystem(true, "sftp").await.ok()?;
        SftpSession::new(channel.into_stream()).await.ok()
    })
    .await
    .ok()
    .flatten();
    let result = match opened {
        Some(sftp) => transfer(&sftp, destination, file_name, bytes, limit).await,
        None => Err("session"),
    };
    let _ = session.disconnect(russh::Disconnect::ByApplication, "", "en").await;

    result.map_err(|step| {
        log_failure(destination.id, SftpFailure::TransferFailed, step);
        SftpFailure::TransferFailed
    })
}

async fn transfer(
    sftp: &SftpSession,
    destination: &ProductionDestination,
    file_name: &str,
    bytes: &[u8],
    limit: Duration,
) -> Result<(), &'static str> {
    let directory = destination
        .remote_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .unwrap_or("/");
    let final_path = if directory.ends_with('/') {
        format!("{directory}{file_name}")
    } else {
        format!("{directory}/{file_name}")
    };
    let part_path = format!("{final_path}.part");

    let write = async {
        let mut file = sftp.create(part_path.as_str()).await.ok()?;
        file.write_all(bytes).await.ok()?;
        file.shutdown().await.ok()
    };
    timeout(limit, write).await.ok().flatten().ok_or("write")?;
    match timeout(limit, sftp.remove_file(final_path.as_str())).await {
        Ok(Ok(())) => {}
        Ok(Err(SftpError::Status(status))) if status.status_code == StatusCode::NoSuchFile => {}
        _ => return Err("remove"),
    }
    match timeout(limit, sftp.rename(part_path.as_str(), final_path.as_str())).await {
        Ok(Ok(())) => Ok(()),
        _ => Err("rename"),
    }
}

fn log_failure(destination_id: i64, failure: SftpFailure, step: &str) {
    tracing::warn!(destination_id, code = failure.code(), step, "SFTP delivery failed");
}

struct PinnedHostKey(String);

#[derive(Debug)]
enum HostKeyError {
    Rejected,
    Ssh(#[allow(dead_code)] russh::Error),
}

impl From<russh::Error> for HostKeyError {
    fn from(error: russh::Error) -> Self {
        Self::Ssh(error)
    }
}

impl client::Handler for PinnedHostKey {
    type Error = HostKeyError;

    /// Only a plain host key is pinned; a certificate never matches.
    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Err(HostKeyError::Rejected);
        };
        match key.to_bytes() {
            Ok(blob) if matches_pinned_fingerprint(&blob, &self.0) => Ok(true),
            _ => Err(HostKeyError::Rejected),
        }
    }
}

/// Whether the key blob hashes to the pinned OpenSSH fingerprint, `SHA256:<base64>` with or
/// without the prefix and its padding. A blank pin or another digest algorithm never matches.
pub fn matches_pinned_fingerprint(key_blob: &[u8], pinned: &str) -> bool {
    let pinned = pinned.trim();
    let digest = match pinned.split_once(':') {
        Some((algorithm, digest)) if algorithm.eq_ignore_ascii_case("SHA256") => digest,
        Some(_) => return false,
        None => pinned,
    };
    let digest = digest.trim_end_matches('=');

    !digest.is_empty() && digest == STANDARD_NO_PAD.encode(Sha256::digest(key_blob))
}

#[cfg(test)]
mod tests {
    use super::matches_pinned_fingerprint;

    #[test]
    fn pinned_fingerprints_match_with_or_without_prefix_and_padding() {
        let blob = b"key";
        let digest = "LHDhK3oGRvkiefQnx7OOczTY5Tic/xZ6HcMOc/gmtoM";
        assert!(matches_pinned_fingerprint(blob, digest));
        assert!(matches_pinned_fingerprint(blob, &format!("SHA256:{digest}=")));
        assert!(matches_pinned_fingerprint(blob, &format!(" sha256:{digest} ")));
        assert!(!matches_pinned_fingerprint(blob, &format!("MD5:{digest}")));
        assert!(!matches_pinned_fingerprint(blob, ""));
        assert!(!matches_pinned_fingerprint(blob, "SHA256:"));
    }
}
