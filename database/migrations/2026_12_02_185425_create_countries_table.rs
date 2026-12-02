use laravel::db::{self, AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("countries", |table| {
            table.id();
            table.string("name");
            table.string("code").length(2).unique();
            table.integer("shipping_cost_cents");
            table.integer("free_shipping_threshold_cents").nullable();
            table.timestamps();

            table.check("countries_code_check", db::raw!("code ~ '^[A-Z][A-Z]$'"));
            table.check("countries_shipping_cost_cents_check", col("shipping_cost_cents").ge(0));
            table.check(
                "countries_free_shipping_threshold_cents_check",
                col("free_shipping_threshold_cents").gt(0),
            );
        })
        .await?;

    // The schema builder has no expression indexes, and a name is taken however it is cased...
    db::query!("CREATE UNIQUE INDEX countries_name_unique ON countries (LOWER(name))")
        .statement()
        .await?;

    Ok(())
}
