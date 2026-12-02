use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The target of the composite key below, so a prompt's subcategory always lies in its category...
    tx.schema()
        .alter("prompt_subcategories", |table| {
            table.unique(["id", "prompt_category_id"]);
        })
        .await?;

    tx.schema()
        .create("prompts", |table| {
            table.id();
            table.integer("position");
            table.string("title").length(255);
            table.text("prompt_text");
            table.foreign_id("prompt_category_id").constrained().no_action_on_delete();
            table.big_integer("prompt_subcategory_id").nullable().index();
            table.string("example_image_filename").length(255).nullable();
            table.foreign_id("price_id").nullable().unique().references("prices").no_action_on_delete();
            table.string("llm").length(255).nullable();
            table.boolean("active");
            table.boolean("archived");
            table.timestamps();

            table.check("prompts_position_check", col("position").gt(0));
            table
                .foreign(["prompt_subcategory_id", "prompt_category_id"])
                .references("prompt_subcategories", ["id", "prompt_category_id"])
                .no_action_on_delete()
                .no_action_on_update();
        })
        .await?;

    tx.schema()
        .create("prompt_prompt_slot_variant", |table| {
            table.foreign_id("prompt_id").constrained().cascade_on_delete();
            table.foreign_id("prompt_slot_variant_id").index().constrained().no_action_on_delete();

            table.unique(["prompt_id", "prompt_slot_variant_id"]);
        })
        .await?;

    Ok(())
}
