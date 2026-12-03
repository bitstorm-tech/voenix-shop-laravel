use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // One row per paid order, written in the paid transition; open while `processed_at` is NULL...
    tx.schema()
        .create("production_requests", |table| {
            table.id();
            table.foreign_id("order_id").unique().constrained().restrict_on_delete();
            table.integer("attempt_count").default(0);
            table.string("last_error_code").length(64).nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("processed_at").nullable();

            table.check("production_requests_attempt_count_check", col("attempt_count").ge(0));
        })
        .await?;

    // One job per order and supplier; its channel is frozen at the split...
    tx.schema()
        .create("production_jobs", |table| {
            table.id();
            table.foreign_id("order_id").constrained().restrict_on_delete();
            table.foreign_id("supplier_id").index().constrained().restrict_on_delete();
            table.enumeration("fulfillment_channel", ["SFTP", "SPOD"]);
            table.string("file_name").length(255);
            table.string("content_sha256").length(64).nullable();
            table.integer("generation_attempt_count").default(0);
            table.string("last_generation_error_code").length(64).nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("generated_at").nullable();
            table.timestamp("prepared_at").nullable();
            table.timestamp("shipped_at").nullable();
            table.foreign_id("shipped_by_user_id").nullable().references("users").null_on_delete();
            table.enumeration("shipped_by_channel", ["SPOD"]).nullable();
            table
                .enumeration("shipping_carrier", ["DHL", "DPD", "GLS", "HERMES", "UPS", "DEUTSCHE_POST", "OTHER"])
                .nullable();
            table.string("shipping_carrier_reported").length(128).nullable();
            table.string("tracking_number").length(128).nullable();

            table.unique(["order_id", "supplier_id"]);
            table.check(
                "production_jobs_generation_attempt_count_check",
                col("generation_attempt_count").ge(0),
            );
        })
        .await?;

    // Shipping data exists only on a shipped job, a shipped job was prepared, and it has one reporter...
    tx.query(
        "ALTER TABLE production_jobs
            ADD CONSTRAINT production_jobs_artifact_check
                CHECK ((content_sha256 IS NULL) = (generated_at IS NULL)),
            ADD CONSTRAINT production_jobs_shipping_check CHECK (
                CASE
                    WHEN shipped_at IS NULL THEN
                        shipped_by_user_id IS NULL AND shipped_by_channel IS NULL
                        AND shipping_carrier IS NULL AND shipping_carrier_reported IS NULL
                        AND tracking_number IS NULL
                    ELSE prepared_at IS NOT NULL
                        AND NOT (shipped_by_user_id IS NOT NULL AND shipped_by_channel IS NOT NULL)
                END
            )",
    )
    .statement()
    .await?;
    tx.query("CREATE INDEX production_jobs_open_index ON production_jobs (supplier_id, id) WHERE shipped_at IS NULL")
        .statement()
        .await?;
    tx.query(
        "CREATE INDEX production_jobs_shipped_index
            ON production_jobs (shipped_at DESC, id DESC) WHERE shipped_at IS NOT NULL",
    )
    .statement()
    .await?;

    // The lines a job was split with: what the supplier packs, never changed afterwards...
    tx.schema()
        .create("production_job_items", |table| {
            table.id();
            table.foreign_id("production_job_id").constrained().cascade_on_delete();
            table.integer("position");
            table.string("article_name").length(255);
            table.string("variant_name").length(255);
            table.string("supplier_article_number").length(255).nullable();
            table.integer("quantity");

            table.unique(["production_job_id", "position"]);
            table.check("production_job_items_position_check", col("position").gt(0));
            table.check("production_job_items_quantity_check", col("quantity").gt(0));
        })
        .await?;

    // One upload of an SFTP job's PDF per enabled destination; open while `delivered_at` is NULL...
    tx.schema()
        .create("production_deliveries", |table| {
            table.id();
            table.foreign_id("production_job_id").constrained().restrict_on_delete();
            table
                .foreign_id("production_destination_id")
                .index()
                .constrained()
                .restrict_on_delete();
            table.integer("attempt_count").default(0);
            table.string("last_error_code").length(64).nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("delivered_at").nullable();

            table.unique(["production_job_id", "production_destination_id"]);
            table.check("production_deliveries_attempt_count_check", col("attempt_count").ge(0));
        })
        .await?;

    // The partner has no idempotency key, so its order id is the only handle a SPOD order ever has...
    tx.schema()
        .create("production_spod_orders", |table| {
            table.id();
            table.foreign_id("production_job_id").unique().constrained().restrict_on_delete();
            table.string("external_reference").length(128).nullable();
            table
                .enumeration("create_state", ["PENDING", "CREATED", "OUTCOME_UNKNOWN"])
                .default("PENDING");
            table.integer("create_ambiguous_count").default(0);
            table.integer("attempt_count").default(0);
            table.string("last_error_code").length(64).nullable();
            table.timestamp("blocked_alerted_at").nullable();
            table.timestamp("created_at").use_current();
            table.timestamp("confirmed_at").nullable();
            table
                .enumeration("remote_state", ["CONFIRMED", "NEEDS_ACTION", "CANCELLED"])
                .nullable();

            table.check(
                "production_spod_orders_create_ambiguous_count_check",
                col("create_ambiguous_count").ge(0),
            );
            table.check("production_spod_orders_attempt_count_check", col("attempt_count").ge(0));
        })
        .await?;
    tx.query(
        "ALTER TABLE production_spod_orders
            ADD CONSTRAINT production_spod_orders_created_check
                CHECK (create_state <> 'CREATED' OR external_reference IS NOT NULL),
            ADD CONSTRAINT production_spod_orders_confirmed_check
                CHECK (confirmed_at IS NULL OR external_reference IS NOT NULL)",
    )
    .statement()
    .await?;
    // Two jobs can never adopt the same partner order...
    tx.query(
        "CREATE UNIQUE INDEX production_spod_orders_external_reference_unique
            ON production_spod_orders (external_reference) WHERE external_reference IS NOT NULL",
    )
    .statement()
    .await?;

    // The design uploaded for one item position, so a later scan skips the upload...
    tx.schema()
        .create("production_spod_designs", |table| {
            table.id();
            table.foreign_id("production_job_id").constrained().cascade_on_delete();
            table.integer("position");
            table.string("design_id").length(128);
            table.timestamp("created_at").use_current();

            table.unique(["production_job_id", "position"]);
            table.check("production_spod_designs_position_check", col("position").gt(0));
        })
        .await?;

    Ok(())
}
