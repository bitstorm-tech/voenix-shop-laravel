use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("prices", |table| {
            table.id();
            table.foreign_id("purchase_vat_id").index().references("vats").no_action_on_delete();
            table.enumeration("purchase_calculation_mode", ["NET", "GROSS"]);
            table.enumeration("purchase_active_row", ["COST", "COST_PERCENT"]);
            table.integer("purchase_price_input_cents");
            table.integer("purchase_cost_input_cents");
            table.decimal("purchase_cost_percent", 6, 2);
            table.foreign_id("sales_vat_id").index().references("vats").no_action_on_delete();
            table.enumeration("sales_calculation_mode", ["NET", "GROSS"]);
            table.enumeration("sales_active_row", ["MARGIN", "MARGIN_PERCENT", "TOTAL"]);
            table.integer("sales_margin_input_cents");
            table.decimal("sales_margin_percent", 6, 2);
            table.integer("sales_total_input_cents");
            table.enumeration("discount_type", ["PERCENTAGE", "FIXED_AMOUNT"]).nullable();
            table.decimal("discount_value", 12, 2).nullable();
            table.timestamps();

            table.check("prices_purchase_price_input_check", col("purchase_price_input_cents").ge(0));
            table.check("prices_purchase_cost_input_check", col("purchase_cost_input_cents").ge(0));
            table.check("prices_purchase_cost_percent_check", col("purchase_cost_percent").ge(0));
            table.check("prices_sales_total_input_check", col("sales_total_input_cents").ge(0));
        })
        .await?;

    tx.query(
        "ALTER TABLE prices
            ADD CONSTRAINT prices_discount_pair_check
                CHECK ((discount_type IS NULL) = (discount_value IS NULL)),
            ADD CONSTRAINT prices_discount_value_check
                CHECK (discount_value > 0),
            ADD CONSTRAINT prices_discount_percentage_check
                CHECK (discount_type <> 'PERCENTAGE' OR discount_value <= 100),
            ADD CONSTRAINT prices_discount_fixed_amount_check
                CHECK (discount_type <> 'FIXED_AMOUNT' OR discount_value = trunc(discount_value))",
    )
    .statement()
    .await?;

    Ok(())
}
