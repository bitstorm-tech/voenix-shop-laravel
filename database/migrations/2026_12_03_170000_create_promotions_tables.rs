use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("promotions", |table| {
            table.id();
            table.string("name").length(255).index();
            table.string("coupon_code").length(64);
            table.enumeration("discount_type", ["PERCENTAGE", "FIXED_AMOUNT"]);
            table.decimal("discount_value", 12, 2);
            table.timestamp("starts_at").nullable();
            table.timestamp("ends_at").nullable();
            table.integer("usage_limit_total").nullable();
            table.integer("usage_limit_per_user").nullable();
            table.boolean("is_active");
            table.timestamps();

            table.check("promotions_discount_value_check", col("discount_value").gt(0));
            table.check("promotions_usage_limit_total_check", col("usage_limit_total").gt(0));
            table.check("promotions_usage_limit_per_user_check", col("usage_limit_per_user").gt(0));
        })
        .await?;

    tx.query(
        "ALTER TABLE promotions
            ADD CONSTRAINT promotions_discount_percentage_check
                CHECK (discount_type <> 'PERCENTAGE' OR discount_value <= 100),
            ADD CONSTRAINT promotions_discount_fixed_amount_check
                CHECK (discount_type <> 'FIXED_AMOUNT' OR discount_value = trunc(discount_value)),
            ADD CONSTRAINT promotions_schedule_check
                CHECK (starts_at IS NULL OR ends_at IS NULL OR starts_at <= ends_at)",
    )
    .statement()
    .await?;

    // Codes are matched regardless of case, but shown as the administrator typed them...
    tx.query("CREATE UNIQUE INDEX promotions_coupon_code_unique ON promotions (upper(coupon_code))")
        .statement()
        .await?;

    // The order that redeemed a promotion joins once orders are ported...
    tx.schema()
        .create("promotion_redemptions", |table| {
            table.id();
            table.foreign_id("promotion_id").constrained().no_action_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.timestamp("redeemed_at");
            table.index(["promotion_id", "user_id"]);
        })
        .await?;

    Ok(())
}
