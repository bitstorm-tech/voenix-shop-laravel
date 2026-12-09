use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("SPOD_REQUEST_INTERVAL_MS", "0"),
            (
                "PRODUCTION_SPOD_WEBHOOK_SECRET",
                "spod-webhook-secret-for-tests-0123456789",
            ),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

/// The outbox mails of one kind, oldest first.
pub async fn outbox(kind: crate::models::MailKind) -> laravel::Result<Vec<crate::models::OutboxMail>> {
    use crate::models::OutboxMail;

    OutboxMail::query()
        .filter(OutboxMail::kind.eq(kind))
        .order_by(OutboxMail::id)
        .get()
        .await
}

/// The rendered HTML of an unsent outbox mail.
pub fn outbox_html(mail: &crate::models::OutboxMail) -> &str {
    mail.content
        .as_ref()
        .and_then(|content| content.html.as_deref())
        .unwrap_or_default()
}
