use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A signed-in upload keeps the guest token too, so it stays reachable when the account is deleted...
    tx.schema()
        .create("print_images", |table| {
            table.id();
            table.string("filename").length(255).unique();
            table.string("guest_token").length(64).nullable().index();
            table.foreign_id("user_id").nullable().index().constrained().null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE print_images ADD CONSTRAINT print_images_owner_check
            CHECK (guest_token IS NOT NULL OR user_id IS NOT NULL)",
    )
    .statement()
    .await?;

    // A cart keeps the one identity it was created with; both are NULL only after its account was deleted...
    tx.schema()
        .create("carts", |table| {
            table.id();
            table.foreign_id("user_id").nullable().index().constrained().null_on_delete();
            table.string("guest_token").length(64).nullable();
            table.enumeration("status", ["ACTIVE", "CHECKED_OUT"]).default("ACTIVE");
            table.foreign_id("promotion_id").nullable().constrained().null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE carts ADD CONSTRAINT carts_single_owner_check
            CHECK (guest_token IS NULL OR user_id IS NULL)",
    )
    .statement()
    .await?;

    // One active cart per owner, which also lets two concurrent first adds meet on one cart...
    tx.query(
        "CREATE UNIQUE INDEX carts_active_user_unique ON carts (user_id)
            WHERE status = 'ACTIVE' AND user_id IS NOT NULL",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE UNIQUE INDEX carts_active_guest_unique ON carts (guest_token)
            WHERE status = 'ACTIVE' AND guest_token IS NOT NULL",
    )
    .statement()
    .await?;

    // The prices are snapshots taken when the line was added, so the prompt may go without losing them...
    tx.schema()
        .create("cart_items", |table| {
            table.id();
            table.foreign_id("cart_id").constrained().cascade_on_delete();
            table.foreign_id("mug_variant_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("spod_variant_id").nullable().constrained().cascade_on_delete();
            table.integer("quantity");
            table.integer("price_cents");
            table.foreign_id("prompt_id").nullable().constrained().null_on_delete();
            table.integer("prompt_price_cents").default(0);
            table.foreign_id("print_image_id").index().constrained().restrict_on_delete();
            table.integer("position");
            table.timestamps();

            table.unique(["cart_id", "position"]);
            table.check("cart_items_quantity_check", col("quantity").between(1, 99));
            table.check("cart_items_price_cents_check", col("price_cents").ge(0));
            table.check("cart_items_prompt_price_cents_check", col("prompt_price_cents").ge(0));
            table.check("cart_items_position_check", col("position").gt(0));
        })
        .await?;

    tx.query(
        "ALTER TABLE cart_items ADD CONSTRAINT cart_items_one_variant_check
            CHECK (num_nonnulls(mug_variant_id, spod_variant_id) = 1)",
    )
    .statement()
    .await?;

    Ok(())
}
