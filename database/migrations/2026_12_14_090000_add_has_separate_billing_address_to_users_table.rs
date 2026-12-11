use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The profile's checkbox, kept apart from the address: it may stay ticked while the address is empty.
    tx.schema()
        .alter("users", |table| {
            table.boolean("has_separate_billing_address").default(false);
        })
        .await?;

    tx.query("UPDATE users SET has_separate_billing_address = billing_address IS NOT NULL")
        .statement()
        .await?;

    Ok(())
}
