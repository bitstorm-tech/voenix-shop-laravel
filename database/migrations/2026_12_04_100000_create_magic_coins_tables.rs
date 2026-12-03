use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("magic_coin_balances", |table| {
            table.id();
            table.foreign_id("user_id").nullable().unique().constrained().cascade_on_delete();
            table.string("guest_token").length(64).nullable().unique();
            table.integer("balance");
            table.timestamps();

            table.check("magic_coin_balances_balance_check", col("balance").ge(0));
        })
        .await?;

    tx.query(
        "ALTER TABLE magic_coin_balances ADD CONSTRAINT magic_coin_balances_owner_check
            CHECK ((user_id IS NOT NULL) <> (guest_token IS NOT NULL))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("magic_coin_requests", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.enumeration("status", ["PENDING", "APPROVED", "REJECTED"]).default("PENDING");
            table.integer("granted_coins").nullable();
            table.boolean("blocked_user").default(false);
            table.foreign_id("decided_by_user_id").nullable().references("users").null_on_delete();
            table.timestamp("decided_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE magic_coin_requests
            ADD CONSTRAINT magic_coin_requests_granted_coins_check
                CHECK ((status = 'APPROVED' AND granted_coins > 0) OR (status <> 'APPROVED' AND granted_coins IS NULL)),
            ADD CONSTRAINT magic_coin_requests_blocked_user_check
                CHECK (status = 'REJECTED' OR NOT blocked_user),
            ADD CONSTRAINT magic_coin_requests_decided_at_check
                CHECK ((status = 'PENDING') = (decided_at IS NULL))",
    )
    .statement()
    .await?;

    // A customer waits for one decision at a time...
    tx.query(
        "CREATE UNIQUE INDEX magic_coin_requests_pending_unique ON magic_coin_requests (user_id)
            WHERE status = 'PENDING'",
    )
    .statement()
    .await?;

    tx.schema()
        .create("magic_coin_request_blocks", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.foreign_id("blocked_by_user_id").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await?;

    Ok(())
}
