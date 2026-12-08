use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Only the link for the latest requested address counts; confirming it clears the column...
    tx.schema()
        .alter("users", |table| {
            table.string("pending_email").nullable();
        })
        .await
}
