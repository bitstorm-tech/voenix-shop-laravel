use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A reservation holds a coupon's capacity from the checkout until the payment redeems or releases it...
    tx.schema()
        .create("promotion_reservations", |table| {
            table.id();
            table.foreign_id("promotion_id").index().constrained().restrict_on_delete();
            table.foreign_id("cart_id").unique().constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.timestamp("created_at");
            table.index(["promotion_id", "user_id"]);
        })
        .await?;

    // Order ids are the customer-facing order numbers; the previous shop issued them up to 10081...
    tx.schema()
        .create("orders", |table| {
            table.id().starting_value(11_000);
            table.foreign_id("cart_id").constrained().restrict_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("guest_token").length(64).nullable().index();
            table.foreign_id("promotion_id").nullable().index().constrained().restrict_on_delete();
            table.string("access_token").length(43).unique();
            table.enumeration("status", ["PENDING", "PAID", "CANCELLED"]).default("PENDING");
            for prefix in ["shipping", "billing"] {
                table.string(format!("{prefix}_first_name")).length(100);
                table.string(format!("{prefix}_last_name")).length(100);
                table.string(format!("{prefix}_street")).length(200);
                table.string(format!("{prefix}_house_number")).length(20);
                table.string(format!("{prefix}_postal_code")).length(10);
                table.string(format!("{prefix}_city")).length(100);
                table.string(format!("{prefix}_country")).length(2);
            }
            table.string("email").length(255);
            table.string("phone").length(50).nullable();
            table.integer("subtotal_cents");
            table.integer("shipping_cost_cents");
            table.integer("discount_cents");
            table.integer("total_cents");
            table.timestamps();
            table.index(["user_id", "created_at"]);

            table.check("orders_subtotal_cents_check", col("subtotal_cents").ge(0));
            table.check("orders_shipping_cost_cents_check", col("shipping_cost_cents").ge(0));
            table.check("orders_discount_cents_check", col("discount_cents").ge(0));
            table.check("orders_total_cents_check", col("total_cents").ge(0));
        })
        .await?;

    tx.query(
        "ALTER TABLE orders ADD CONSTRAINT orders_total_consistent_check
            CHECK (total_cents = subtotal_cents + shipping_cost_cents - discount_cents)",
    )
    .statement()
    .await?;

    // One live order per cart; a cancelled order frees the cart for another checkout...
    tx.query("CREATE UNIQUE INDEX orders_live_cart_unique ON orders (cart_id) WHERE status <> 'CANCELLED'")
        .statement()
        .await?;

    // Everything from the article type down is a snapshot, so an order survives its article...
    tx.schema()
        .create("order_items", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.integer("position");
            table.enumeration("article_type", ["MUG", "SPOD"]);
            table.big_integer("article_id");
            table.big_integer("variant_id");
            table.string("article_name").length(255);
            table.string("variant_name").length(255);
            table.string("supplier_article_number").length(255).nullable();
            table.integer("print_template_width_mm").nullable();
            table.integer("print_template_height_mm").nullable();
            table.integer("document_format_width_mm").nullable();
            table.integer("document_format_height_mm").nullable();
            table.integer("document_format_margin_bottom_mm").nullable();
            table.string("spod_hotspot").length(64).nullable();
            table.integer("vat_percent");
            table.integer("quantity");
            table.integer("price_cents");
            table.integer("prompt_price_cents").default(0);
            table.foreign_id("prompt_id").nullable().constrained().null_on_delete();
            table.foreign_id("print_image_id").index().constrained().restrict_on_delete();
            table.timestamps();

            table.unique(["order_id", "position"]);
            table.check("order_items_position_check", col("position").gt(0));
            table.check("order_items_quantity_check", col("quantity").between(1, 99));
            table.check("order_items_price_cents_check", col("price_cents").ge(0));
            table.check("order_items_prompt_price_cents_check", col("prompt_price_cents").ge(0));
            table.check("order_items_vat_percent_check", col("vat_percent").between(0, 100));
        })
        .await?;

    // `CANCELED` with one L is Mollie's word for a payment; an order is `CANCELLED`...
    tx.schema()
        .create("payments", |table| {
            table.id();
            table.foreign_id("order_id").index().constrained().restrict_on_delete();
            table.string("mollie_payment_id").length(64).unique();
            table.enumeration(
                "status",
                ["OPEN", "PENDING", "AUTHORIZED", "PAID", "FAILED", "CANCELED", "EXPIRED"],
            );
            table.integer("amount_cents");
            table.text("checkout_url");
            table.integer("refunded_amount_cents").default(0);
            table.integer("charged_back_amount_cents").default(0);
            table.timestamps();

            table.check("payments_amount_cents_check", col("amount_cents").gt(0));
            table.check("payments_refunded_amount_cents_check", col("refunded_amount_cents").ge(0));
            table.check(
                "payments_charged_back_amount_cents_check",
                col("charged_back_amount_cents").ge(0),
            );
        })
        .await?;

    // One live payment per order; a payment that ended frees the order for another attempt...
    tx.query(
        "CREATE UNIQUE INDEX payments_live_order_unique ON payments (order_id)
            WHERE status NOT IN ('FAILED', 'CANCELED', 'EXPIRED')",
    )
    .statement()
    .await?;

    // The append-only history of an order: one row per transition that changed something...
    tx.schema()
        .create("order_events", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.timestamp("occurred_at");
            table.string("kind").length(64);
            table.enumeration("actor_type", ["SYSTEM", "CUSTOMER", "ADMIN", "SUPPLIER", "CHANNEL"]);
            table.big_integer("actor_id").nullable();
            table.string("cause").length(64).nullable();
            table.jsonb("details").nullable();
            table.index(["order_id", "id"]);
        })
        .await?;

    // Promotions never wrote a redemption before orders existed, so the table is empty...
    tx.schema()
        .alter("promotion_redemptions", |table| {
            table.foreign_id("order_id").unique().constrained().restrict_on_delete();
        })
        .await?;

    Ok(())
}
