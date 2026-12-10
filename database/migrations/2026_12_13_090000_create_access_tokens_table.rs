use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Only the SHA-256 of a token is stored; the plain token leaves the server once. Deleting the
    // row revokes it, and it goes away with its admin...
    tx.schema()
        .create("access_tokens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.string("token_hash").unique();
            table.timestamp("created_at").use_current();
            table.timestamp("last_used_at").nullable();
        })
        .await?;

    tx.query("ALTER TABLE access_tokens ADD CONSTRAINT access_tokens_name_not_blank CHECK (btrim(name) <> '')")
        .statement()
        .await?;

    Ok(())
}
