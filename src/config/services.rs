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
}

#[derive(Debug, Clone, Section)]
pub struct Sweego {
    #[env("SWEEGO_API_KEY")]
    pub api_key: Option<String>,
}
