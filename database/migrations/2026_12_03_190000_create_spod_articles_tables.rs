use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A synced article of the print-on-demand partner. The Spreadconnect columns are written by a sync run
    // only; the shop owns `active`, the category path, the position, the sales price and the default variant.
    tx.schema()
        .create("spod_articles", |table| {
            table.id();
            table.integer("position");
            table.string("name").length(255);
            table.string("description_short").length(1000);
            table.string("description_long").length(5000);
            table.boolean("active");
            table.foreign_id("article_category_id").nullable().constrained().no_action_on_delete();
            table.big_integer("article_subcategory_id").nullable().index();
            table.foreign_id("supplier_id").constrained().no_action_on_delete();
            table.foreign_id("price_id").nullable().unique().references("prices").no_action_on_delete();
            table.foreign_id("production_destination_id").constrained().no_action_on_delete();
            table.enumeration("environment", ["PRODUCTION", "STAGING"]);
            table.string("spreadconnect_article_id").length(64);
            table.timestamp("synced_at");
            table.timestamp("missing_since").nullable();
            table.big_integer("product_type_id");
            table.string("product_type_name").length(255);
            table.string("hotspot").length(64).nullable();
            table.decimal("print_frame_left_pct", 5, 2).nullable();
            table.decimal("print_frame_top_pct", 5, 2).nullable();
            table.decimal("print_frame_width_pct", 5, 2).nullable();
            table.decimal("print_frame_height_pct", 5, 2).nullable();
            table.text("print_mask").nullable();
            table.string("size_chart_image_filename").length(255).nullable();
            table.string("size_chart_url").length(1024).nullable();
            table.timestamps();

            table.check("spod_articles_position_check", col("position").gt(0));
            table.check("spod_articles_product_type_id_check", col("product_type_id").gt(0));
            table
                .unique(["production_destination_id", "environment", "spreadconnect_article_id"])
                .name("spod_articles_spreadconnect_article_unique");
            table
                .foreign(["article_subcategory_id", "article_category_id"])
                .references("article_subcategories", ["id", "article_category_id"])
                .no_action_on_delete()
                .no_action_on_update();
        })
        .await?;

    // A frame is measured as a whole or not at all. A full-bleed frame may overhang the mockup but has to
    // overlap it. The hotspot is what the frame was measured for, and the mask is the visible part of it.
    tx.query(
        "ALTER TABLE spod_articles
            ADD CONSTRAINT spod_articles_subcategory_requires_category_check
                CHECK (article_subcategory_id IS NULL OR article_category_id IS NOT NULL),
            ADD CONSTRAINT spod_articles_print_frame_check CHECK (
                (
                    print_frame_left_pct IS NULL
                    AND print_frame_top_pct IS NULL
                    AND print_frame_width_pct IS NULL
                    AND print_frame_height_pct IS NULL
                )
                OR (
                    print_frame_left_pct IS NOT NULL
                    AND print_frame_top_pct IS NOT NULL
                    AND print_frame_width_pct IS NOT NULL
                    AND print_frame_height_pct IS NOT NULL
                    AND print_frame_width_pct > 0
                    AND print_frame_height_pct > 0
                    AND print_frame_width_pct <= 400
                    AND print_frame_height_pct <= 400
                    AND print_frame_left_pct >= -300
                    AND print_frame_top_pct >= -300
                    AND print_frame_left_pct < 100
                    AND print_frame_top_pct < 100
                    AND print_frame_left_pct + print_frame_width_pct > 0
                    AND print_frame_top_pct + print_frame_height_pct > 0
                )
            ),
            ADD CONSTRAINT spod_articles_hotspot_with_frame_check
                CHECK ((hotspot IS NULL) = (print_frame_left_pct IS NULL)),
            ADD CONSTRAINT spod_articles_print_mask_with_frame_check
                CHECK (print_mask IS NULL OR print_frame_left_pct IS NOT NULL),
            ADD CONSTRAINT spod_articles_active_check CHECK (
                NOT active OR (price_id IS NOT NULL AND article_category_id IS NOT NULL AND hotspot IS NOT NULL)
            )",
    )
    .statement()
    .await?;

    // One colour of an article, in the partner's order. A sync never deletes one, so its variants keep their ids.
    tx.schema()
        .create("spod_appearances", |table| {
            table.id();
            table.foreign_id("spod_article_id").constrained().cascade_on_delete();
            table.big_integer("spreadconnect_appearance_id");
            table.string("color_name").length(64);
            table.string("color_hex").length(7);
            table.integer("position");

            table.check(
                "spod_appearances_spreadconnect_appearance_id_check",
                col("spreadconnect_appearance_id").gt(0),
            );
            table.unique(["spod_article_id", "spreadconnect_appearance_id"]);
        })
        .await?;

    // One colour in one size. Variants are matched by the product triple and never deleted, so old orders resolve.
    tx.schema()
        .create("spod_variants", |table| {
            table.id();
            table.foreign_id("spod_article_id").constrained().cascade_on_delete();
            table.foreign_id("spod_appearance_id").constrained().cascade_on_delete();
            table.string("size_label").length(64);
            table.big_integer("product_type_id");
            table.big_integer("size_id");
            table.string("spreadconnect_variant_id").length(64);
            table.string("sku").length(128).nullable();
            table.boolean("is_default");
            table.boolean("active");

            table.check(
                "spod_variants_product_ids_check",
                col("product_type_id").gt(0) & col("size_id").gt(0),
            );
        })
        .await?;

    // Deferred: two colours or sizes the partner swapped names between are written one row after the other,
    // and only the committed state has to be unique. At most one default; that an article has one is the
    // write path's rule.
    tx.query(
        "ALTER TABLE spod_appearances
            ADD CONSTRAINT spod_appearances_color_name_unique
                UNIQUE (spod_article_id, color_name) DEFERRABLE INITIALLY DEFERRED",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE spod_variants
            ADD CONSTRAINT spod_variants_appearance_size_unique
                UNIQUE (spod_appearance_id, size_label) DEFERRABLE INITIALLY DEFERRED,
            ADD CONSTRAINT spod_variants_product_unique
                UNIQUE (spod_article_id, product_type_id, spod_appearance_id, size_id) DEFERRABLE INITIALLY DEFERRED",
    )
    .statement()
    .await?;
    tx.query("CREATE UNIQUE INDEX spod_variants_default_unique ON spod_variants (spod_article_id) WHERE is_default")
        .statement()
        .await?;

    // The pictures of a colour: every listing image in the partner's order, and at most one blank front mockup.
    tx.schema()
        .create("spod_images", |table| {
            table.id();
            table.foreign_id("spod_appearance_id").constrained().cascade_on_delete();
            table.enumeration("role", ["LISTING", "MOCKUP"]);
            table.integer("position");
            table.string("spreadconnect_image_id").length(64).nullable();
            table.string("filename").length(255);
            table.string("source_url").length(1024).nullable();

            table.unique(["spod_appearance_id", "role", "position"]);
        })
        .await?;
    tx.query("CREATE UNIQUE INDEX spod_images_mockup_unique ON spod_images (spod_appearance_id) WHERE role = 'MOCKUP'")
        .statement()
        .await?;

    // One letter of the size chart picture for one size the article sells, in millimetres.
    tx.schema()
        .create("spod_size_measurements", |table| {
            table.id();
            table.foreign_id("spod_article_id").constrained().cascade_on_delete();
            table.big_integer("size_id");
            table.string("name").length(32);
            table.decimal("value_mm", 6, 1);

            table.check("spod_size_measurements_value_mm_check", col("value_mm").gt(0));
            table.unique(["spod_article_id", "size_id", "name"]);
        })
        .await?;

    Ok(())
}
