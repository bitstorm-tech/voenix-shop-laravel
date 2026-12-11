use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::console::{Console, command};
use laravel::db;
use laravel::model::update;
use laravel::validation::Validate;
use sha2::{Digest, Sha256};

use crate::models::ProductionDestination;

/// The last source migration the mapping in `legacy_import.sql` was written against.
const SOURCE_VERSION: i32 = 50;
/// The oldest source migration the import still brings forward to `SOURCE_VERSION` itself.
const OLDEST_SOURCE_VERSION: i32 = 48;

/// The source's own V49 and V50, minus what the mapping does not read: the restored schema is
/// dropped after the import, so changing it in place costs nothing.
const SOURCE_UPGRADES: [(i32, &str); 2] = [
    (
        49,
        "ALTER TABLE voenix.order_events ADD COLUMN note text;
        ALTER TABLE voenix.production_requests ADD COLUMN cancelled_at timestamptz",
    ),
    (
        50,
        "UPDATE voenix.prompts SET llm = 'fal-ai/nano-banana-2/edit'
            WHERE llm IS NULL OR llm NOT IN ('fal-ai/nano-banana-2/edit', 'openai/gpt-image-2.6/sunburst/edit');
        ALTER TABLE voenix.prompt_slot_variants DROP COLUMN llm",
    ),
];

/// Replace this shop's data with the TypeScript shop's, read from its schema `voenix` restored into
/// this database. Runs in one transaction and drops the schema when it succeeds.
#[command("legacy:import")]
pub async fn import(
    /// Skip the confirmation; every shop table of this database is replaced.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let restored = db::query!("SELECT to_regclass('voenix.schema_migrations') IS NOT NULL")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    let version = if restored {
        db::query!("SELECT max(version) FROM voenix.schema_migrations")
            .scalar::<Option<i32>>()
            .await?
            .flatten()
    } else {
        None
    };
    let Some(version) = version.filter(|version| (OLDEST_SOURCE_VERSION..=SOURCE_VERSION).contains(version)) else {
        console.error(format!(
            "Restore the schema `voenix` of the TypeScript shop at a migration from V{OLDEST_SOURCE_VERSION} to V{SOURCE_VERSION} into this database first."
        ));
        return Ok(1);
    };

    let refused = accounts_with_refused_email().await?;
    if !refused.is_empty() {
        console.error(format!(
            "Fix these in the source first:\naccounts whose email address the login refuses: {}",
            refused.join(", ")
        ));
        return Ok(1);
    }

    if !force
        && !console
            .confirm("Replace every shop table of this database?")
            .default(false)
            .await?
    {
        return Ok(1);
    }

    let has_destinations = db::query!("SELECT EXISTS (SELECT 1 FROM voenix.production_destinations)")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    let secrets_key = if has_destinations {
        console
            .password("PRODUCTION_SECRETS_KEY of the TypeScript shop")
            .await?
    } else {
        String::new()
    };

    let (counts, unpaid) = db::transaction(async |tx| {
        for (_, upgrade) in SOURCE_UPGRADES.iter().filter(|(target, _)| *target > version) {
            tx.query(*upgrade).unprepared().await?;
        }
        tx.query(include_str!("legacy_import.sql")).unprepared().await?;
        reseal_destination_secrets(&secrets_key).await?;
        let counts = verify_counts().await?;
        let unpaid = paid_orders_without_paid_event().await?;
        db::query!("DROP SCHEMA voenix CASCADE").statement().await?;

        Ok((counts, unpaid))
    })
    .await?;

    console.table(["Table", "Rows"], counts);
    if !unpaid.is_empty() {
        console.warn(format!(
            "Paid orders without ORDER_PAID, whose invoice cannot be dated: {}",
            unpaid.join(", ")
        ));
    }
    console.success("The data of the TypeScript shop is imported.");

    Ok(0)
}

/// The login checks an address before it looks for the account, by a stricter rule than the source's...
#[derive(Validate)]
struct LoginEmail {
    #[validate(required, email, max_length(255))]
    email: String,
}

async fn accounts_with_refused_email() -> laravel::Result<Vec<String>> {
    let rows = db::query!("SELECT id::text AS id, lower(email) AS email FROM voenix.users ORDER BY id")
        .select()
        .await?;

    let mut refused = Vec::new();
    for row in rows {
        let email: String = row.try_get("email")?;
        if (LoginEmail { email }).validate().await.is_err() {
            refused.push(row.try_get("id")?);
        }
    }

    Ok(refused)
}

async fn reseal_destination_secrets(key: &str) -> laravel::Result<()> {
    let rows = db::query!(
        "SELECT d.id, coalesce(sftp.password, spod.access_token) AS sealed
        FROM voenix.production_destinations d
        LEFT JOIN voenix.production_destination_sftp sftp ON sftp.id = d.id
        LEFT JOIN voenix.production_destination_spod spod ON spod.id = d.id
        ORDER BY d.id"
    )
    .select()
    .await?;

    for row in rows {
        let id: i64 = row.try_get("id")?;
        let sealed: Option<String> = row.try_get("sealed")?;
        let Some(secret) = sealed.and_then(|sealed| open_legacy_secret(&sealed, key)) else {
            return Err(laravel::Error::msg(format!(
                "The secret of production destination {id} does not open with this key."
            )));
        };

        update!(ProductionDestination::query().filter(ProductionDestination::id.eq(id)) { secret }).await?;
    }

    Ok(())
}

/// `enc:v1:` and base64url of IV, ciphertext and tag: AES-256-GCM under SHA-256 of
/// `production-secrets:<key>`, as the TypeScript shop's secret box seals it.
fn open_legacy_secret(sealed: &str, key: &str) -> Option<String> {
    let bytes = URL_SAFE_NO_PAD.decode(sealed.strip_prefix("enc:v1:")?).ok()?;
    let (iv, ciphertext) = bytes.split_at_checked(12)?;
    let key = Sha256::digest(format!("production-secrets:{key}"));
    let plaintext = Aes256Gcm::new_from_slice(&key)
        .ok()?
        .decrypt(&Nonce::try_from(iv).ok()?, ciphertext)
        .ok()?;

    String::from_utf8(plaintext).ok()
}

/// Every source table against its target, less the rows the import leaves behind on purpose.
async fn verify_counts() -> laravel::Result<Vec<[String; 2]>> {
    let rows = db::query!(
        "SELECT name, source, target FROM (VALUES
            ('countries', (SELECT count(*) FROM voenix.countries), (SELECT count(*) FROM countries)),
            ('vats', (SELECT count(*) FROM voenix.value_added_taxes), (SELECT count(*) FROM vats)),
            ('suppliers', (SELECT count(*) FROM voenix.suppliers), (SELECT count(*) FROM suppliers)),
            ('prices', (SELECT count(*) FROM voenix.prices), (SELECT count(*) FROM prices)),
            ('article_categories', (SELECT count(*) FROM voenix.article_categories), (SELECT count(*) FROM article_categories)),
            ('article_subcategories', (SELECT count(*) FROM voenix.article_subcategories), (SELECT count(*) FROM article_subcategories)),
            ('mugs', (SELECT count(*) FROM voenix.article_mugs), (SELECT count(*) FROM mugs)),
            ('mug_variants', (SELECT count(*) FROM voenix.article_mug_variants), (SELECT count(*) FROM mug_variants)),
            ('production_destinations', (SELECT count(*) FROM voenix.production_destinations), (SELECT count(*) FROM production_destinations)),
            ('spod_articles', (SELECT count(*) FROM voenix.article_spod_articles), (SELECT count(*) FROM spod_articles)),
            ('spod_appearances', (SELECT count(*) FROM voenix.article_spod_appearances), (SELECT count(*) FROM spod_appearances)),
            ('spod_images', (SELECT count(*) FROM voenix.article_spod_images), (SELECT count(*) FROM spod_images)),
            ('spod_size_measurements', (SELECT count(*) FROM voenix.article_spod_size_measurements), (SELECT count(*) FROM spod_size_measurements)),
            ('spod_variants', (SELECT count(*) FROM voenix.article_spod_variants), (SELECT count(*) FROM spod_variants)),
            ('prompt_categories', (SELECT count(*) FROM voenix.prompt_categories), (SELECT count(*) FROM prompt_categories)),
            ('prompt_subcategories', (SELECT count(*) FROM voenix.prompt_subcategories), (SELECT count(*) FROM prompt_subcategories)),
            ('prompt_slots', (SELECT count(*) FROM voenix.prompt_slots), (SELECT count(*) FROM prompt_slots)),
            ('prompt_slot_variants', (SELECT count(*) FROM voenix.prompt_slot_variants), (SELECT count(*) FROM prompt_slot_variants)),
            ('prompts', (SELECT count(*) FROM voenix.prompts), (SELECT count(*) FROM prompts)),
            ('prompt_prompt_slot_variant', (SELECT count(*) FROM voenix.prompt_slot_variant_mappings), (SELECT count(*) FROM prompt_prompt_slot_variant)),
            ('promotions', (SELECT count(*) FROM voenix.promotions), (SELECT count(*) FROM promotions)),
            ('users', (SELECT count(*) FROM voenix.users), (SELECT count(*) FROM users)),
            ('magic_coin_balances', (SELECT count(*) FROM voenix.magic_coins), (SELECT count(*) FROM magic_coin_balances)),
            ('magic_coin_requests', (SELECT count(*) FROM voenix.magic_coin_requests), (SELECT count(*) FROM magic_coin_requests)),
            ('magic_coin_request_blocks', (SELECT count(*) FROM voenix.magic_coin_request_blocks), (SELECT count(*) FROM magic_coin_request_blocks)),
            ('print_images', (SELECT count(*) FROM voenix.print_images), (SELECT count(*) FROM print_images)),
            ('carts', (SELECT count(*) FROM voenix.carts), (SELECT count(*) FROM carts)),
            ('cart_items', (SELECT count(*) FROM voenix.cart_items WHERE print_image_id IS NOT NULL), (SELECT count(*) FROM cart_items)),
            ('promotion_reservations', (SELECT count(*) FROM voenix.promotion_reservations), (SELECT count(*) FROM promotion_reservations)),
            ('orders', (SELECT count(*) FROM voenix.orders), (SELECT count(*) FROM orders)),
            ('order_items', (SELECT count(*) FROM voenix.order_items), (SELECT count(*) FROM order_items)),
            ('order_events', (SELECT count(*) FROM voenix.order_events), (SELECT count(*) FROM order_events)),
            ('payments', (SELECT count(*) FROM voenix.payments), (SELECT count(*) FROM payments)),
            ('promotion_redemptions', (SELECT count(*) FROM voenix.promotion_redemptions), (SELECT count(*) FROM promotion_redemptions)),
            ('production_requests', (SELECT count(*) FROM voenix.production_requests), (SELECT count(*) FROM production_requests)),
            ('production_jobs', (SELECT count(*) FROM voenix.production_jobs), (SELECT count(*) FROM production_jobs)),
            ('production_job_items', (SELECT count(*) FROM voenix.production_job_items), (SELECT count(*) FROM production_job_items)),
            ('production_deliveries', (SELECT count(*) FROM voenix.production_deliveries), (SELECT count(*) FROM production_deliveries)),
            ('production_spod_orders', (SELECT count(*) FROM voenix.production_spod_orders), (SELECT count(*) FROM production_spod_orders)),
            ('production_spod_designs', (SELECT count(*) FROM voenix.production_spod_designs), (SELECT count(*) FROM production_spod_designs)),
            ('operations_findings', (SELECT count(*) FROM voenix.operations_findings WHERE subject_type <> 'EMAIL'), (SELECT count(*) FROM operations_findings))
        ) counted(name, source, target)"
    )
    .select()
    .await?;

    let mut counts = Vec::new();
    for row in rows {
        let (name, source, target): (String, i64, i64) =
            (row.try_get("name")?, row.try_get("source")?, row.try_get("target")?);
        if source != target {
            return Err(laravel::Error::msg(format!(
                "{name}: {source} rows in the source, {target} imported."
            )));
        }
        counts.push([name, target.to_string()]);
    }

    Ok(counts)
}

async fn paid_orders_without_paid_event() -> laravel::Result<Vec<String>> {
    let rows = db::query!(
        "SELECT id::text AS id FROM orders o
        WHERE status = 'PAID' AND NOT EXISTS (SELECT 1 FROM order_events e WHERE e.order_id = o.id AND e.kind = 'ORDER_PAID')
        ORDER BY id"
    )
    .select()
    .await?;

    rows.iter().map(|row| row.try_get("id")).collect()
}
