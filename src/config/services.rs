use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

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
