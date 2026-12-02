use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("prompt_slots", |table| {
            table.id();
            table.string("name").length(255);
            table.integer("position");
            table.timestamps();

            table.check("prompt_slots_position_check", col("position").gt(0));
        })
        .await?;

    tx.schema()
        .create("prompt_slot_variants", |table| {
            table.id();
            table.foreign_id("prompt_slot_id").constrained().no_action_on_delete();
            table.string("name").length(255);
            table.text("prompt");
            table.string("description").length(1000).nullable();
            table.string("llm").length(255).nullable();
            table.timestamps();
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX prompt_slots_name_unique ON prompt_slots (LOWER(name))")
        .statement()
        .await?;
    // Unique across all slots: the same name in two slots would be the same variant twice.
    tx.query("CREATE UNIQUE INDEX prompt_slot_variants_name_unique ON prompt_slot_variants (LOWER(name))")
        .statement()
        .await?;

    Ok(())
}
