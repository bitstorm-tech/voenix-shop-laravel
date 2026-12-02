use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("suppliers", |table| {
            table.id();
            table.string("name");
            table.string("title").nullable();
            table.string("first_name").nullable();
            table.string("last_name").nullable();
            table.string("street").nullable();
            table.string("house_number").nullable();
            table.string("city").nullable();
            table.string("postal_code").length(20).nullable();
            table.foreign_id("country_id").nullable().constrained().null_on_delete();
            table.string("phone_number1").nullable();
            table.string("phone_number2").nullable();
            table.string("phone_number3").nullable();
            table.string("email").nullable();
            table.string("website").nullable();
            table.timestamps();
        })
        .await
}
