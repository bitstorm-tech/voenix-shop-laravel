use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("production_destinations", |table| {
            table.id();
            table.foreign_id("supplier_id").constrained().no_action_on_delete();
            table.enumeration("channel", ["SFTP", "SPOD"]);
            table.string("label").length(255);
            table.boolean("enabled");
            table.string("notification_email").length(255).nullable();
            table.string("notification_name").length(255).nullable();
            table.string("host").length(255).nullable();
            table.integer("port").nullable();
            table.string("username").length(255).nullable();
            table.string("host_key_fingerprint").length(255).nullable();
            table.string("remote_path").length(1024).nullable();
            table.enumeration("environment", ["PRODUCTION", "STAGING"]).nullable();
            table.text("secret");
            table.integer("timeout_seconds");
            table.timestamps();

            table.check("production_destinations_port_check", col("port").between(1, 65535));
            table.check("production_destinations_timeout_seconds_check", col("timeout_seconds").between(1, 3600));
        })
        .await?;

    // One table for both channels, so these checks keep each row completely configured for its own channel...
    tx.query(
        "ALTER TABLE production_destinations
            ADD CONSTRAINT production_destinations_sftp_check CHECK (
                channel <> 'SFTP' OR (
                    host IS NOT NULL AND port IS NOT NULL AND username IS NOT NULL
                    AND host_key_fingerprint IS NOT NULL AND remote_path IS NOT NULL
                    AND environment IS NULL
                )
            ),
            ADD CONSTRAINT production_destinations_spod_check CHECK (
                channel <> 'SPOD' OR (
                    environment IS NOT NULL
                    AND host IS NULL AND port IS NULL AND username IS NULL
                    AND host_key_fingerprint IS NULL AND remote_path IS NULL
                )
            )",
    )
    .statement()
    .await?;

    // Jobs go to the enabled SPOD account of their supplier, so a second one would make that pick ambiguous...
    tx.query(
        "CREATE UNIQUE INDEX production_destinations_enabled_spod_unique
            ON production_destinations (supplier_id) WHERE enabled AND channel = 'SPOD'",
    )
    .statement()
    .await?;

    Ok(())
}
