use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Country, User, Vat};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // User::factory().count(10).create().await?;

    create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    create!(User::factory().admin() {
        name: "Admin",
        email: "admin@example.com",
    })
    .await?;

    for (name, code) in [
        ("Germany", "DE"),
        ("France", "FR"),
        ("Italy", "IT"),
        ("Austria", "AT"),
        ("Belgium", "BE"),
        ("Netherlands", "NL"),
        ("Spain", "ES"),
        ("Sweden", "SE"),
    ] {
        create!(Country {
            name,
            code,
            shipping_cost_cents: 490,
            free_shipping_threshold_cents: 5000,
        })
        .await?;
    }

    create!(Vat {
        name: "Standard",
        percent: 19,
        is_default: true
    })
    .await?;
    create!(Vat {
        name: "Reduced",
        percent: 7,
        is_default: false
    })
    .await?;

    Ok(())
}
