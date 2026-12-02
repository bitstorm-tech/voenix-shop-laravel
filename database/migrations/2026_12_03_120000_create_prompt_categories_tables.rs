use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("prompt_categories", |table| {
            table.id();
            table.string("name").length(200);
            table.integer("position");
            table.boolean("active");
            table.timestamps();

            table.check("prompt_categories_position_check", col("position").gt(0));
        })
        .await?;

    tx.schema()
        .create("prompt_subcategories", |table| {
            table.id();
            table.foreign_id("prompt_category_id").constrained().no_action_on_delete();
            table.string("name").length(200);
            table.string("description").length(1000).nullable();
            table.integer("position");
            table.boolean("active");
            table.timestamps();

            table.check("prompt_subcategories_position_check", col("position").gt(0));
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX prompt_categories_name_unique ON prompt_categories (LOWER(name))")
        .statement()
        .await?;
    tx.query(
        "CREATE UNIQUE INDEX prompt_subcategories_name_unique
            ON prompt_subcategories (prompt_category_id, LOWER(name))",
    )
    .statement()
    .await?;

    Ok(())
}
