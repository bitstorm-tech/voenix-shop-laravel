use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Deferred, because reordering renumbers one row at a time and passes through duplicates...
    tx.query(
        "ALTER TABLE article_categories
            ADD CONSTRAINT article_categories_position_unique UNIQUE (position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE article_subcategories
            ADD CONSTRAINT article_subcategories_category_position_unique
                UNIQUE (article_category_id, position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE mugs
            ADD CONSTRAINT mugs_position_unique UNIQUE (position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE spod_articles
            ADD CONSTRAINT spod_articles_position_unique UNIQUE (position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE prompt_slots
            ADD CONSTRAINT prompt_slots_position_unique UNIQUE (position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE prompt_categories
            ADD CONSTRAINT prompt_categories_position_unique UNIQUE (position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE prompt_subcategories
            ADD CONSTRAINT prompt_subcategories_category_position_unique
                UNIQUE (prompt_category_id, position) DEFERRABLE INITIALLY DEFERRED;
        ALTER TABLE prompts
            ADD CONSTRAINT prompts_position_unique UNIQUE (position) DEFERRABLE INITIALLY DEFERRED",
    )
    .unprepared()
    .await?;

    // The e-mail is the login name, so it is taken however it is cased...
    tx.query("CREATE UNIQUE INDEX users_email_lower_unique ON users (LOWER(email))")
        .statement()
        .await?;

    // A measurement is either unknown or a real length; zero would produce an unusable production page...
    tx.query(
        "ALTER TABLE order_items
            ADD CONSTRAINT order_items_measurements_check CHECK (
                (print_template_width_mm IS NULL OR print_template_width_mm > 0)
                AND (print_template_height_mm IS NULL OR print_template_height_mm > 0)
                AND (document_format_width_mm IS NULL OR document_format_width_mm > 0)
                AND (document_format_height_mm IS NULL OR document_format_height_mm > 0)
                AND (document_format_margin_bottom_mm IS NULL OR document_format_margin_bottom_mm >= 0)
            );
        ALTER TABLE spod_size_measurements
            ADD CONSTRAINT spod_size_measurements_size_id_check CHECK (size_id > 0),
            ADD CONSTRAINT spod_size_measurements_name_check CHECK (name <> '')",
    )
    .unprepared()
    .await?;

    // At most one row, written in the transaction that records a scan's findings: the age of
    // `finished_at` shows a worker that stopped scanning, from any process and across restarts...
    tx.schema()
        .create("operations_last_scan", |table| {
            table.small_integer("id").primary().default(1);
            table.timestamp("finished_at");

            table.check("operations_last_scan_id_check", col("id").eq(1));
        })
        .await?;

    Ok(())
}
