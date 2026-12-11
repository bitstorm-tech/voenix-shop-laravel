use laravel::config::filesystems::DiskConfig;
use laravel::config::logging::LogFormat;
use laravel::config::mail::Mail;
use laravel::config::{Config, Section};
use laravel::validation::Validate;
use laravel::{db, storage};

use crate::models::{ProductionChannel, ProductionDestination};

#[derive(Debug, Clone, Section)]
pub struct Spod {
    /// The pause between two calls to the Spreadconnect API, which allows 60 per minute and account.
    #[env("SPOD_REQUEST_INTERVAL_MS", default = 1050)]
    pub request_interval_ms: u64,
    /// The secret path segment of the production webhook the partner calls; at least 32
    /// characters, otherwise no SPOD destination can be saved and no SPOD job is submitted.
    #[env("PRODUCTION_SPOD_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
    /// The public origin the partner reaches this shop at, when it is not `APP_URL`.
    #[env("PRODUCTION_SPOD_WEBHOOK_BASE_URL")]
    pub webhook_base_url: Option<String>,
}

impl Spod {
    pub fn webhook_secret(&self) -> Option<&str> {
        self.webhook_secret.as_deref().filter(|secret| secret.len() >= 32)
    }
}

#[derive(Debug, Clone, Section)]
pub struct Sweego {
    #[env("SWEEGO_API_KEY")]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Generator {
    /// Answers every image unchanged instead of calling fal.ai; coins are still spent.
    #[env("GENERATOR_DUMMY_MODE", default = false)]
    pub dummy_mode: bool,
    #[env("GENERATOR_API_KEY")]
    pub api_key: Option<String>,
    /// How many generations all visitors together may start per hour; each one costs money.
    #[env("GENERATOR_GLOBAL_MAX_PER_HOUR", default = 200)]
    pub global_max_per_hour: u32,
}

#[derive(Debug, Clone, Section)]
pub struct Operations {
    /// The comma-separated addresses that hear about new Magic Coin requests, SPOD jobs that need a
    /// decision, and new operations findings.
    #[env("OPERATIONS_ALERT_EMAIL")]
    pub alert_email: Option<String>,
}

impl Operations {
    pub fn alert_emails(&self) -> Vec<String> {
        self.alert_email
            .iter()
            .flat_map(|list| list.split(','))
            .map(str::trim)
            .filter(|address| !address.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

#[derive(Debug, Clone, Section)]
pub struct Mollie {
    #[env("MOLLIE_API_KEY")]
    pub api_key: Option<String>,
    /// The secret path segment of the webhook URL Mollie calls; at least 16 characters, otherwise
    /// every webhook is refused.
    #[env("MOLLIE_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
}

impl Mollie {
    pub fn webhook_secret(&self) -> Option<&str> {
        self.webhook_secret.as_deref().filter(|secret| secret.len() >= 16)
    }
}

/// What keeps this configuration from running the shop, one line naming the variable each. In
/// production the application refuses to start on any of them.
pub async fn startup_problems(config: &Config) -> Vec<String> {
    let mut problems = Vec::new();
    let mut problem = |message: &str| problems.push(message.to_owned());

    if config.mail.default != "log" && config.mail.from.email() == Mail::default().from.email() {
        problem("MAIL_FROM_ADDRESS is required when MAIL_MAILER sends mail");
    }
    if config.mail.default == "sweego" && is_blank(&config.section::<Sweego>().api_key) {
        problem("SWEEGO_API_KEY is required when MAIL_MAILER is sweego");
    }

    let generator = config.section::<Generator>();
    if !generator.dummy_mode && is_blank(&generator.api_key) {
        problem("GENERATOR_API_KEY is required unless GENERATOR_DUMMY_MODE is true");
    }

    let mollie = config.section::<Mollie>();
    if is_blank(&mollie.api_key) {
        problem("MOLLIE_API_KEY is required");
    }
    if mollie.webhook_secret().is_none() {
        problem("MOLLIE_WEBHOOK_SECRET must be at least 16 characters");
    }

    let spod = config.section::<Spod>();
    let alert_emails = config.section::<Operations>().alert_emails();
    if !is_blank(&spod.webhook_secret) {
        if spod.webhook_secret().is_none() {
            problem("PRODUCTION_SPOD_WEBHOOK_SECRET must be at least 32 characters");
        }
        // The SPOD jobs that need a decision would otherwise wait without anyone hearing of them...
        if alert_emails.is_empty() {
            problem("OPERATIONS_ALERT_EMAIL is required when PRODUCTION_SPOD_WEBHOOK_SECRET is set");
        }
    }
    // Its jobs would be submitted, but the partner's answers could never reach the shop...
    if is_blank(&spod.webhook_secret) && has_spod_destination().await {
        problem("PRODUCTION_SPOD_WEBHOOK_SECRET is required while a SPOD destination exists");
    }
    for address in alert_emails {
        if (AlertEmail { address }).validate().await.is_err() {
            problem("OPERATIONS_ALERT_EMAIL must be a comma-separated list of email addresses");
            break;
        }
    }

    // Only a JSON line names the route in place of a path that carries a webhook secret or link token...
    let logging = &config.logging;
    if logging
        .channels
        .iter()
        .any(|channel| channel.format.unwrap_or(logging.format) != LogFormat::Json)
    {
        problem("LOG_FORMAT must be json");
    }

    // Every mailed link carries a token, which plain HTTP would put in the open...
    if !config.app.url.starts_with("https://") && !is_local_http(&config.app.url) {
        problem("APP_URL must use HTTPS outside localhost");
    }

    for (name, disk) in &config.filesystems.disks {
        if let DiskConfig::Local(local) = disk
            && !is_writable(name).await
        {
            problems.push(format!(
                "the storage directory {} of disk {name} must be writable",
                local.root.display()
            ));
        }
    }

    problems
}

/// What is fine on a developer's machine but not in a shop served over HTTPS.
pub async fn startup_warnings(config: &Config) -> Vec<String> {
    if !config.app.url.starts_with("https://") {
        return Vec::new();
    }

    let mut warnings = Vec::new();
    if config.mail.default == "log" {
        warnings.push("MAIL_MAILER=log while APP_URL uses HTTPS; no mail reaches a customer".to_owned());
    }
    if config.section::<Generator>().dummy_mode {
        warnings
            .push("GENERATOR_DUMMY_MODE=true while APP_URL uses HTTPS; every image comes back unchanged".to_owned());
    }
    let ssl = db::query!("SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()")
        .scalar::<bool>()
        .await;
    if matches!(ssl, Ok(Some(false))) {
        warnings.push("the database connection is not encrypted; set sslmode=require in DATABASE_URL unless the database is only reachable on a private network".to_owned());
    }

    warnings
}

/// Logs the configuration without its secrets, and the [startup warnings](startup_warnings).
pub async fn log_startup(config: &Config) {
    let generator = config.section::<Generator>();
    let mollie_mode = match config.section::<Mollie>().api_key.as_deref() {
        Some(key) if key.starts_with("live_") => "live",
        Some(key) if key.starts_with("test_") => "test",
        _ => "unknown",
    };

    tracing::info!(
        app_url = config.app.url,
        mailer = config.mail.default,
        mollie_mode,
        generator_dummy_mode = generator.dummy_mode,
        spod = config.section::<Spod>().webhook_secret().is_some(),
        operations_alert_emails = config.section::<Operations>().alert_emails().len(),
        "startup configuration"
    );

    for warning in startup_warnings(config).await {
        tracing::warn!("{warning}");
    }
}

#[derive(Validate)]
struct AlertEmail {
    #[validate(email)]
    address: String,
}

// A missing table means the first `migrate` has yet to run, and so that no destination exists...
async fn has_spod_destination() -> bool {
    ProductionDestination::query()
        .filter(ProductionDestination::channel.eq(ProductionChannel::Spod))
        .exists()
        .await
        .unwrap_or(false)
}

async fn is_writable(disk: &str) -> bool {
    let Ok(disk) = storage::disk(disk) else {
        return false;
    };

    disk.put(".write-check", "").await.is_ok() && disk.delete(".write-check").await.is_ok()
}

fn is_blank(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|value| value.trim().is_empty())
}

fn is_local_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();

    ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| {
        authority
            .strip_prefix(host)
            .is_some_and(|port| port.is_empty() || port.starts_with(':'))
    })
}
