use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // The shop cannot ship without them, and the seeder must never run in production...
    tx.query(
        "INSERT INTO countries (name, code, shipping_cost_cents, free_shipping_threshold_cents, created_at, updated_at)
        VALUES
            ('Germany', 'DE', 599, 5000, NOW(), NOW()),
            ('France', 'FR', 799, 10000, NOW(), NOW()),
            ('Italy', 'IT', 799, 10000, NOW(), NOW()),
            ('Austria', 'AT', 699, 7500, NOW(), NOW()),
            ('Belgium', 'BE', 699, 7500, NOW(), NOW()),
            ('Netherlands', 'NL', 699, 7500, NOW(), NOW()),
            ('Spain', 'ES', 799, 10000, NOW(), NOW()),
            ('Sweden', 'SE', 699, 7500, NOW(), NOW())",
    )
    .statement()
    .await?;

    Ok(())
}
