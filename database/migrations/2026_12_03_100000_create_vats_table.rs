use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("vats", |table| {
            table.id();
            table.string("name").unique();
            table.integer("percent");
            table.text("description").nullable();
            table.boolean("is_default");
            table.timestamps();

            table.check("vats_percent_check", col("percent").between(0, 100));
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX vats_single_default ON vats (is_default) WHERE is_default")
        .statement()
        .await?;

    Ok(())
}
