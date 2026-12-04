use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The partner's stock of a variant, apart from `active` because a stock scan never activates: a sold-out
    // variant comes back by itself once restocked. `NULL` means never read and hides the variant like `0`...
    tx.schema()
        .alter("spod_variants", |table| {
            table.integer("spod_stock").nullable();
        })
        .await
}
