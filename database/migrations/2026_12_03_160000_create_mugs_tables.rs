use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The target of the composite key below, so a mug's subcategory always lies in its category...
    tx.schema()
        .alter("article_subcategories", |table| {
            table.unique(["id", "article_category_id"]);
        })
        .await?;

    tx.schema()
        .create("mugs", |table| {
            table.id();
            table.integer("position");
            table.string("name").length(255);
            table.string("description_short").length(1000);
            table.string("description_long").length(5000);
            table.boolean("active");
            table.foreign_id("article_category_id").nullable().constrained().no_action_on_delete();
            table.big_integer("article_subcategory_id").nullable().index();
            table.foreign_id("supplier_id").nullable().constrained().no_action_on_delete();
            table.string("supplier_article_name").length(255).nullable();
            table.string("supplier_article_number").length(255).nullable();
            table.foreign_id("price_id").nullable().unique().references("prices").no_action_on_delete();
            table.enumeration("print_aspect_ratio", ["16:9", "1:1"]);
            table.integer("height_mm").nullable();
            table.integer("diameter_mm").nullable();
            table.integer("print_template_width_mm").nullable();
            table.integer("print_template_height_mm").nullable();
            table.string("filling_quantity").length(255).nullable();
            table.boolean("dishwasher_safe").nullable();
            table.integer("document_format_width_mm").nullable();
            table.integer("document_format_height_mm").nullable();
            table.integer("document_format_margin_bottom_mm").nullable();
            table.timestamps();

            table.check("mugs_position_check", col("position").gt(0));
            table
                .foreign(["article_subcategory_id", "article_category_id"])
                .references("article_subcategories", ["id", "article_category_id"])
                .no_action_on_delete()
                .no_action_on_update();
        })
        .await?;

    // The details are one value: all measurements or none, and only the filling quantity is optional within.
    // A visible mug is a complete one.
    tx.query(
        "ALTER TABLE mugs
            ADD CONSTRAINT mugs_subcategory_requires_category_check
                CHECK (article_subcategory_id IS NULL OR article_category_id IS NOT NULL),
            ADD CONSTRAINT mugs_details_all_or_none_check CHECK (
                (
                    height_mm IS NOT NULL
                    AND diameter_mm IS NOT NULL
                    AND print_template_width_mm IS NOT NULL
                    AND print_template_height_mm IS NOT NULL
                    AND dishwasher_safe IS NOT NULL
                    AND document_format_width_mm IS NOT NULL
                    AND document_format_height_mm IS NOT NULL
                    AND document_format_margin_bottom_mm IS NOT NULL
                )
                OR (
                    height_mm IS NULL
                    AND diameter_mm IS NULL
                    AND print_template_width_mm IS NULL
                    AND print_template_height_mm IS NULL
                    AND dishwasher_safe IS NULL
                    AND filling_quantity IS NULL
                    AND document_format_width_mm IS NULL
                    AND document_format_height_mm IS NULL
                    AND document_format_margin_bottom_mm IS NULL
                )
            ),
            ADD CONSTRAINT mugs_measurements_check CHECK (
                height_mm > 0
                AND diameter_mm > 0
                AND print_template_width_mm > 0
                AND print_template_height_mm > 0
                AND document_format_width_mm > 0
                AND document_format_height_mm > 0
                AND document_format_margin_bottom_mm >= 0
            ),
            ADD CONSTRAINT mugs_active_check CHECK (
                NOT active OR (price_id IS NOT NULL AND article_category_id IS NOT NULL AND height_mm IS NOT NULL)
            )",
    )
    .statement()
    .await?;

    tx.schema()
        .create("mug_variants", |table| {
            table.id();
            table.foreign_id("mug_id").constrained().cascade_on_delete();
            table.string("name").length(255);
            table.string("inside_color_code").length(255);
            table.string("outside_color_code").length(255);
            table.boolean("is_default");
            table.boolean("active");
            table.string("example_image_filename").length(255).nullable();
            table.timestamps();
        })
        .await?;

    // At most one default per mug; that a mug with variants has one is the write path's rule.
    tx.query("CREATE UNIQUE INDEX mug_variants_default_unique ON mug_variants (mug_id) WHERE is_default")
        .statement()
        .await?;

    Ok(())
}
