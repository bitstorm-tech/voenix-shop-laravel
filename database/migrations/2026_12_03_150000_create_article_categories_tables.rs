use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("article_categories", |table| {
            table.id();
            table.string("name").length(200);
            table.string("description").length(1000).nullable();
            table.integer("position");
            table.boolean("active");
            table.timestamps();

            table.check("article_categories_position_check", col("position").gt(0));
        })
        .await?;

    tx.schema()
        .create("article_subcategories", |table| {
            table.id();
            table.foreign_id("article_category_id").constrained().no_action_on_delete();
            table.string("name").length(200);
            table.string("description").length(1000).nullable();
            table.string("example_image_filename").length(255).nullable();
            table.integer("position");
            table.boolean("active");
            table.timestamps();

            table.check("article_subcategories_position_check", col("position").gt(0));
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX article_categories_name_unique ON article_categories (LOWER(name))")
        .statement()
        .await?;
    tx.query(
        "CREATE UNIQUE INDEX article_subcategories_name_unique
            ON article_subcategories (article_category_id, LOWER(name))",
    )
    .statement()
    .await?;

    Ok(())
}
