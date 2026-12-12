use app::models::{
    CartItem, ImageModel, Order, OrderEvent, OrderStatus, ProductionDestination, ProductionRequest, Prompt, User,
};
use laravel::db;
use laravel::testing::prelude::*;

const KEY_QUESTION: &str = "PRODUCTION_SECRETS_KEY of the TypeScript shop";

/// The TypeScript shop's schema `voenix` with a small shop in it, as a dump restores it.
async fn restore_old_shop() -> laravel::Result<()> {
    let connection = db::default_connection()?;
    connection
        .query(include_str!("fixtures/legacy_schema.sql"))
        .unprepared()
        .await?;
    connection
        .query(include_str!("fixtures/legacy_data.sql"))
        .unprepared()
        .await?;

    Ok(())
}

async fn old_schema_exists() -> laravel::Result<bool> {
    Ok(db::query!("SELECT to_regclass('voenix.users') IS NOT NULL")
        .scalar::<bool>()
        .await?
        .unwrap_or(false))
}

#[laravel::test]
async fn a_customer_of_the_old_shop_finds_her_order_after_the_import(app: Application) -> laravel::Result<()> {
    restore_old_shop().await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_successful()
        .assert_output_contains("order_items");

    let customer = User::find_or_fail(2).await?;
    app.post("/login")
        .form(json!({ "email": "kundin@example.com", "password": "old secret" }))
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&customer);
    app.get("/orders")
        .acting_as(&customer)
        .await
        .assert_inertia()
        .has_count("orders", 1)
        .equals("orders.0.order_id", 11000)
        .equals("orders.0.total", 2489)
        .equals("orders.0.payment_status", "PAID");
    app.get("/order/pV8f1oQz3bW6yK2sN9tR4mX7cA0eH5jL1uD8gF3iB6k")
        .await
        .assert_inertia()
        .equals("order.order_id", 11000);

    let admin = User::find_or_fail(1).await?;
    assert!(admin.is_admin);
    app.get("/admin/orders/11000")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Orders/Show")
        .equals("timeline.order.shipping_address.city", "Hamburg")
        .has_count("timeline.order.payments", 1)
        .has_count("timeline.events", 2);

    Ok(())
}

#[laravel::test]
async fn the_import_maps_what_the_two_schemas_store_differently(app: Application) -> laravel::Result<()> {
    restore_old_shop().await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_successful();

    assert_eq!(&*ProductionDestination::find_or_fail(1).await?.secret, "sftp-pass");
    assert_eq!(&*ProductionDestination::find_or_fail(2).await?.secret, "spod-token");

    let supplier_login = User::find_or_fail(3).await?;
    assert_eq!(supplier_login.supplier_id, Some(1));
    assert!(!supplier_login.is_customer);
    let unconfirmed = User::find_or_fail(4).await?;
    assert!(unconfirmed.email_verified_at.is_none());
    let customer = User::find_or_fail(2).await?;
    assert_eq!(customer.email, "kundin@example.com");
    assert!(customer.billing_address.is_none());
    assert!(!customer.has_separate_billing_address);

    let guest_item = CartItem::find_or_fail(2).await?;
    assert_eq!(
        (guest_item.mug_variant_id, guest_item.spod_variant_id),
        (None, Some(201))
    );
    assert!(CartItem::find(3).await?.is_none());
    let findings = db::query!("SELECT string_agg(subject_type, ',') FROM operations_findings")
        .scalar::<String>()
        .await?;
    assert_eq!(findings.as_deref(), Some("PAYMENT"));

    assert_eq!(Order::factory().create().await?.id, 11041);
    assert!(!old_schema_exists().await?);

    Ok(())
}

#[laravel::test]
async fn the_import_needs_the_old_schema_and_a_confirmation(app: Application) -> laravel::Result<()> {
    app.command("legacy:import --force")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Restore the schema `voenix`");

    restore_old_shop().await?;
    app.command("legacy:import")
        .expects_confirmation("Replace every shop table of this database?", false)
        .await
        .assert_exit_code(1);
    assert!(old_schema_exists().await?);

    Ok(())
}

#[laravel::test]
async fn the_import_changes_nothing_when_the_source_breaks_a_rule_of_this_schema(
    app: Application,
) -> laravel::Result<()> {
    let existing = User::factory().create().await?;
    restore_old_shop().await?;
    db::query!(
        "UPDATE voenix.order_items SET print_image_id = NULL;
        UPDATE voenix.promotions SET discount_value = 150"
    )
    .unprepared()
    .await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_failed()
        .assert_error_output_contains("order items without a print image: 1")
        .assert_error_output_contains("promotions above 100 % or with a fractional amount: 1");

    assert!(User::find(existing.id).await?.is_some());
    assert!(old_schema_exists().await?);

    Ok(())
}

#[laravel::test]
async fn the_import_changes_nothing_with_a_wrong_key(app: Application) -> laravel::Result<()> {
    let existing = User::factory().create().await?;
    restore_old_shop().await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "another-key")
        .await
        .assert_failed()
        .assert_error_output_contains("production destination 1 does not open");

    assert!(User::find(existing.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_second_import_replaces_the_first(app: Application) -> laravel::Result<()> {
    for _ in 0..2 {
        restore_old_shop().await?;
        app.command("legacy:import --force")
            .expects_password(KEY_QUESTION, "legacy-secrets-key")
            .await
            .assert_successful();
    }

    assert_eq!(User::query().count().await?, 4);

    Ok(())
}

#[laravel::test]
async fn the_import_names_a_redemption_whose_customer_was_deleted(app: Application) -> laravel::Result<()> {
    restore_old_shop().await?;
    db::query!(
        "INSERT INTO voenix.promotion_redemptions (id, promotion_id, user_id, redeemed_at, order_id)
        VALUES (7, 1, 999, now(), 11000)"
    )
    .statement()
    .await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_failed()
        .assert_error_output_contains("promotion redemptions of deleted customers: 7");
    assert!(old_schema_exists().await?);

    Ok(())
}

#[laravel::test]
async fn the_import_names_an_account_whose_address_the_login_would_refuse(app: Application) -> laravel::Result<()> {
    restore_old_shop().await?;
    db::query!(
        "UPDATE voenix.users SET email = CASE id WHEN 2 THEN 'kundin@example..com' ELSE '' END WHERE id IN (2, 3)"
    )
    .statement()
    .await?;

    app.command("legacy:import --force")
        .await
        .assert_failed()
        .assert_error_output_contains("accounts whose email address the login refuses: 2, 3");
    assert!(old_schema_exists().await?);

    Ok(())
}

#[laravel::test]
async fn a_source_at_v48_gets_the_default_image_model(app: Application) -> laravel::Result<()> {
    restore_old_shop().await?;
    db::query!(
        "UPDATE voenix.prompts SET llm = 'gpt-image-1';
        UPDATE voenix.prompt_slot_variants SET llm = 'flux'"
    )
    .unprepared()
    .await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_successful();

    assert_eq!(Prompt::find_or_fail(1).await?.llm, ImageModel::NanoBanana);
    assert!(ProductionRequest::find_or_fail(1).await?.cancelled_at.is_none());

    Ok(())
}

async fn restore_v49_with_a_cancelled_order() -> laravel::Result<()> {
    restore_old_shop().await?;
    db::query!(
        "SET search_path TO voenix;
        ALTER TABLE order_events
            ADD COLUMN note text,
            ADD CONSTRAINT ck_order_events_note_length CHECK (note IS NULL OR char_length(note) BETWEEN 1 AND 1000);
        ALTER TABLE production_requests ADD COLUMN cancelled_at timestamptz;
        INSERT INTO schema_migrations (version, name, checksum) VALUES (49, 'manual_order_status', '-');
        RESET search_path;
        UPDATE voenix.orders SET status = 'CANCELLED' WHERE id = 11000;
        UPDATE voenix.production_requests SET cancelled_at = '2025-02-12 09:00:00+01' WHERE order_id = 11000;
        INSERT INTO voenix.order_events (id, order_id, occurred_at, kind, actor_type, actor_id, cause, details, note)
        VALUES (3, 11000, '2025-02-12 09:00:00+01', 'ORDER_CANCELLED', 'ADMIN', 1, 'MANUAL', '{{}}', 'Kundin hat storniert')"
    )
    .unprepared()
    .await?;

    Ok(())
}

async fn assert_cancellation_preserved() -> laravel::Result<()> {
    assert_eq!(Order::find_or_fail(11000).await?.status, OrderStatus::Cancelled);
    let event = OrderEvent::find_or_fail(3).await?;
    assert_eq!(event.note.as_deref(), Some("Kundin hat storniert"));
    let request = ProductionRequest::find_or_fail(1).await?;
    assert_eq!(request.cancelled_at, Some("2025-02-12T08:00:00Z".parse()?));

    Ok(())
}

#[laravel::test]
async fn a_source_at_v49_keeps_the_cancellation_while_upgrading_the_image_model(
    app: Application,
) -> laravel::Result<()> {
    restore_v49_with_a_cancelled_order().await?;
    db::query!("UPDATE voenix.prompts SET llm = 'gpt-image-1'")
        .statement()
        .await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_successful();

    assert_eq!(Prompt::find_or_fail(1).await?.llm, ImageModel::NanoBanana);
    assert_cancellation_preserved().await
}

#[laravel::test]
async fn a_source_at_v50_keeps_its_image_model_notes_and_stopped_production(app: Application) -> laravel::Result<()> {
    restore_v49_with_a_cancelled_order().await?;
    db::query!(
        "SET search_path TO voenix;
        UPDATE prompts SET llm = 'fal-ai/nano-banana-2/edit'
        WHERE llm IS NULL OR llm NOT IN ('fal-ai/nano-banana-2/edit', 'openai/gpt-image-2.6/sunburst/edit');
        ALTER TABLE prompts
            ALTER COLUMN llm SET NOT NULL,
            ALTER COLUMN llm SET DEFAULT 'fal-ai/nano-banana-2/edit',
            ADD CONSTRAINT ck_prompts_llm CHECK (llm IN ('fal-ai/nano-banana-2/edit', 'openai/gpt-image-2.6/sunburst/edit'));
        ALTER TABLE prompt_slot_variants DROP COLUMN llm;
        INSERT INTO schema_migrations (version, name, checksum) VALUES (50, 'prompt_image_model', '-');
        RESET search_path;
        UPDATE voenix.prompts SET llm = 'openai/gpt-image-2.6/sunburst/edit'"
    )
    .unprepared()
    .await?;

    app.command("legacy:import --force")
        .expects_password(KEY_QUESTION, "legacy-secrets-key")
        .await
        .assert_successful();

    assert_eq!(Prompt::find_or_fail(1).await?.llm, ImageModel::GptImage);
    assert_cancellation_preserved().await
}
