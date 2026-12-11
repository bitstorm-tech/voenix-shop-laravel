use app::config::services;
use app::models::ProductionDestination;
use laravel::config::filesystems::LocalDisk;
use laravel::db;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_database_session_gives_up_on_locks_and_slow_statements(_app: Application) -> laravel::Result<()> {
    let lock_timeout = db::query!("SHOW lock_timeout").scalar::<String>().await?;
    let statement_timeout = db::query!("SHOW statement_timeout").scalar::<String>().await?;

    assert_eq!(lock_timeout.as_deref(), Some("10s"));
    assert_eq!(statement_timeout.as_deref(), Some("30s"));

    Ok(())
}

#[laravel::test]
async fn every_page_tells_the_browser_what_it_may_load_and_send(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_header("x-frame-options", "DENY")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin")
        .assert_header_contains("content-security-policy", "frame-ancestors 'none'")
        .assert_header_contains("content-security-policy", "script-src 'self' 'unsafe-inline'")
        .assert_header_missing("strict-transport-security");
}

#[laravel::test]
async fn over_https_the_browser_must_stay_on_https(app: Application) {
    app.get("/")
        .header("x-forwarded-proto", "https")
        .await
        .assert_ok()
        .assert_header("strict-transport-security", "max-age=31536000; includeSubDomains")
        .assert_header_contains("content-security-policy", "upgrade-insecure-requests");
}

#[laravel::test]
async fn a_page_whose_url_carries_a_token_sends_no_referrer(app: Application) {
    for path in [
        "/reset-password/some-token",
        "/confirm-change-email/1",
        "/order/some-token",
    ] {
        app.get(path).await.assert_header("referrer-policy", "no-referrer");
    }
}

#[laravel::test]
async fn a_page_travels_compressed_when_the_browser_accepts_it(app: Application) {
    app.get("/")
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");
}

#[laravel::test]
async fn the_readiness_check_asks_the_database(app: Application) {
    app.get("/api/ready")
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json(json!({ "status": "ready" }));
}

#[laravel::test]
async fn the_old_liveness_check_still_answers(app: Application) {
    app.get("/api/health")
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json(json!({ "status": "ok" }));
}

#[laravel::test]
async fn a_built_asset_may_be_cached_for_good(app: Application) -> laravel::Result<()> {
    let dir = format!("{}/public/build/assets", env!("CARGO_MANIFEST_DIR"));
    let file = format!("{dir}/platform-test-0a1b2c3d.js");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(&file, "export {};")?;

    let response = app.get("/build/assets/platform-test-0a1b2c3d.js").await;
    std::fs::remove_file(&file)?;

    response
        .assert_ok()
        .assert_header("cache-control", "public, max-age=31536000, immutable");

    Ok(())
}

fn shop_ready_for_customers() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://shop.voenix.de"),
            ("LOG_FORMAT", "json"),
            ("MAIL_MAILER", "sweego"),
            ("MAIL_FROM_ADDRESS", "shop@voenix.de"),
            ("SWEEGO_API_KEY", "sweego-key"),
            ("GENERATOR_API_KEY", "fal-key"),
            ("MOLLIE_API_KEY", "test_mollie"),
            ("MOLLIE_WEBHOOK_SECRET", "mollie-webhook-secret"),
            ("OPERATIONS_ALERT_EMAIL", "ops@voenix.de, joe@voenix.de"),
        ])
        .create()
}

#[laravel::test(app = shop_ready_for_customers)]
async fn a_complete_configuration_starts() {
    assert_eq!(
        services::startup_problems(&laravel::config()).await,
        Vec::<String>::new()
    );
}

fn shop_missing_its_secrets() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "http://shop.voenix.de"),
            ("MAIL_MAILER", "sweego"),
            ("MOLLIE_WEBHOOK_SECRET", "too-short"),
            ("PRODUCTION_SPOD_WEBHOOK_SECRET", "also-too-short"),
            ("OPERATIONS_ALERT_EMAIL", "ops@voenix.de, not an address"),
        ])
        .create()
}

#[laravel::test(app = shop_missing_its_secrets)]
async fn an_incomplete_configuration_names_every_variable() {
    assert_eq!(
        services::startup_problems(&laravel::config()).await,
        [
            "MAIL_FROM_ADDRESS is required when MAIL_MAILER sends mail",
            "SWEEGO_API_KEY is required when MAIL_MAILER is sweego",
            "GENERATOR_API_KEY is required unless GENERATOR_DUMMY_MODE is true",
            "MOLLIE_API_KEY is required",
            "MOLLIE_WEBHOOK_SECRET must be at least 16 characters",
            "PRODUCTION_SPOD_WEBHOOK_SECRET must be at least 32 characters",
            "OPERATIONS_ALERT_EMAIL must be a comma-separated list of email addresses",
            "LOG_FORMAT must be json",
            "APP_URL must use HTTPS outside localhost",
        ]
    );
}

fn spod_without_alerts() -> Application {
    app::testing::configure()
        .with_env("OPERATIONS_ALERT_EMAIL", "")
        .create()
}

#[laravel::test(app = spod_without_alerts)]
async fn spod_needs_someone_to_alert() {
    let problems = services::startup_problems(&laravel::config()).await;

    assert!(
        problems.contains(&"OPERATIONS_ALERT_EMAIL is required when PRODUCTION_SPOD_WEBHOOK_SECRET is set".to_owned())
    );
}

fn spod_without_its_webhook_secret() -> Application {
    app::testing::configure()
        .with_env("PRODUCTION_SPOD_WEBHOOK_SECRET", "")
        .create()
}

#[laravel::test(app = spod_without_its_webhook_secret)]
async fn a_spod_destination_needs_the_webhook_secret() -> laravel::Result<()> {
    let problem = "PRODUCTION_SPOD_WEBHOOK_SECRET is required while a SPOD destination exists".to_owned();
    assert!(!services::startup_problems(&laravel::config()).await.contains(&problem));

    ProductionDestination::factory().spod().create().await?;

    assert!(services::startup_problems(&laravel::config()).await.contains(&problem));

    Ok(())
}

fn storage_beneath_a_file() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config
                .filesystems
                .add_disk("image-cache", LocalDisk::new("/dev/null/cache"));
        })
        .create()
}

#[laravel::test(app = storage_beneath_a_file)]
async fn a_storage_directory_must_be_writable() {
    let problems = services::startup_problems(&laravel::config()).await;

    assert!(
        problems.contains(&"the storage directory /dev/null/cache of disk image-cache must be writable".to_owned())
    );
    assert!(!problems.iter().any(|problem| problem.contains("disk public")));
}

#[laravel::test(app = shop_ready_for_customers)]
async fn an_unencrypted_database_connection_is_a_warning() {
    let warnings = services::startup_warnings(&laravel::config()).await;

    assert!(
        warnings
            .iter()
            .any(|warning| warning.starts_with("the database connection is not encrypted"))
    );
}
