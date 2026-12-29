use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.drop_column("name");
            table.boolean("is_customer").default(true);
            table.foreign_id("supplier_id").nullable().constrained().no_action_on_delete();
            table.jsonb("shipping_address").nullable();
            table.jsonb("billing_address").nullable();
        })
        .await
}
