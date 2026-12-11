use app::models::{PromptSlot, PromptSlotVariant, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn only_administrators_manage_prompt_slots(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let slot = PromptSlot::factory().create().await?;
    let variant = create!(PromptSlotVariant::factory() { prompt_slot: &slot }).await?;

    app.get("/admin/prompt-slots")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/admin/prompt-slots")
        .acting_as(&customer)
        .await
        .assert_redirect_to("/");
    app.post("/admin/prompt-slots")
        .acting_as(&customer)
        .json(json!({ "name": "Subject" }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/prompt-slots/{}", slot.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/admin/prompt-slot-variants")
        .acting_as(&customer)
        .json(json!({ "prompt_slot_id": slot.id, "name": "Portrait", "prompt": "A portrait" }))
        .await
        .assert_forbidden();
    app.put(format!("/admin/prompt-slot-variants/{}", variant.id))
        .acting_as(&customer)
        .json(json!({ "name": "Portrait", "prompt": "A portrait" }))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/prompt-slot-variants/{}", variant.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();

    app.assert_database_count("prompt_slots", 1).await;
    app.assert_database_count("prompt_slot_variants", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_slots_in_order_and_variants_by_name(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let background = create!(PromptSlot::factory() { name: "Background", position: 2 }).await?;
    let subject = create!(PromptSlot::factory() { name: "Subject", position: 1 }).await?;
    create!(PromptSlotVariant::factory() { prompt_slot: &subject, name: "Portrait" }).await?;
    create!(PromptSlotVariant::factory() {
        prompt_slot: &background,
        name: "Beach",
        prompt: "On a beach",
        description: "Summer",
        llm: "flux",
    })
    .await?;

    app.get("/admin/prompt-slots")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/PromptSlots/Index")
        .has_count("slots", 2)
        .equals("slots.0.name", "Subject")
        .equals("slots.1.name", "Background")
        .has_count("variants", 2)
        .first("variants", |variant| {
            variant
                .equals("prompt_slot_id", background.id)
                .equals("name", "Beach")
                .equals("prompt", "On a beach")
                .equals("description", "Summer")
                .equals("llm", "flux")
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn a_new_slot_goes_last(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(PromptSlot::factory() { name: "Subject", position: 3 }).await?;

    app.post("/admin/prompt-slots")
        .acting_as(&admin)
        .json(json!({ "name": " Background " }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/PromptSlots/Index")
        .flash("toast", "Background was created.");

    app.assert_database_has("prompt_slots", json!({ "name": "Background", "position": 4 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn slot_names_are_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(PromptSlot::factory() { name: "Subject" }).await?;
    let background = create!(PromptSlot::factory() { name: "Background", position: 2 }).await?;

    app.post("/admin/prompt-slots")
        .acting_as(&admin)
        .json(json!({ "name": " " }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/prompt-slots")
        .acting_as(&admin)
        .json(json!({ "name": "x".repeat(256) }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/prompt-slots")
        .acting_as(&admin)
        .json(json!({ "name": "SUBJECT" }))
        .await
        .assert_invalid(&["name"]);
    app.put(format!("/admin/prompt-slots/{}", background.id))
        .acting_as(&admin)
        .json(json!({ "name": "subject" }))
        .await
        .assert_invalid(&["name"]);

    app.put(format!("/admin/prompt-slots/{}", background.id))
        .acting_as(&admin)
        .json(json!({ "name": "Scenery" }))
        .await
        .assert_redirect_to("/admin/prompt-slots");

    app.assert_database_count("prompt_slots", 2).await;
    app.assert_database_has(
        "prompt_slots",
        json!({ "id": background.id, "name": "Scenery", "position": 2 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_slot_is_deleted_only_without_variants(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let subject = PromptSlot::factory().create().await?;
    let background = PromptSlot::factory().create().await?;
    create!(PromptSlotVariant::factory() { prompt_slot: &subject }).await?;

    app.delete(format!("/admin/prompt-slots/{}", subject.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["prompt_slot"]);
    app.delete(format!("/admin/prompt-slots/{}", background.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", format!("{} was deleted.", background.name))
        .has_count("slots", 1);

    app.assert_database_has("prompt_slots", json!({ "id": subject.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_creates_a_variant(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let slot = PromptSlot::factory().create().await?;

    app.post("/admin/prompt-slot-variants")
        .acting_as(&admin)
        .json(json!({
            "prompt_slot_id": slot.id,
            "name": " Portrait ",
            "prompt": " A close portrait ",
            "description": " ",
            "llm": "flux",
        }))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Admin/PromptSlots/Index")
        .flash("toast", "Portrait was created.");

    app.assert_database_has(
        "prompt_slot_variants",
        json!({
            "prompt_slot_id": slot.id,
            "name": "Portrait",
            "prompt": "A close portrait",
            "description": null,
            "llm": "flux",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn variant_input_is_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let subject = PromptSlot::factory().create().await?;
    let background = PromptSlot::factory().create().await?;
    create!(PromptSlotVariant::factory() { prompt_slot: &subject, name: "Portrait" }).await?;
    let beach = create!(PromptSlotVariant::factory() { prompt_slot: &background, name: "Beach" }).await?;

    app.post("/admin/prompt-slot-variants")
        .acting_as(&admin)
        .json(json!({
            "prompt_slot_id": background.id + 100,
            "name": " ",
            "prompt": "x".repeat(10001),
            "description": "x".repeat(1001),
            "llm": "x".repeat(256),
        }))
        .await
        .assert_invalid(&["prompt_slot_id", "name", "prompt", "description", "llm"]);
    app.post("/admin/prompt-slot-variants")
        .acting_as(&admin)
        .json(json!({ "prompt_slot_id": background.id, "name": "Shore", "prompt": " " }))
        .await
        .assert_invalid(&["prompt"]);
    app.post("/admin/prompt-slot-variants")
        .acting_as(&admin)
        .json(json!({ "prompt_slot_id": background.id, "name": "PORTRAIT", "prompt": "Elsewhere" }))
        .await
        .assert_invalid(&["name"]);
    app.put(format!("/admin/prompt-slot-variants/{}", beach.id))
        .acting_as(&admin)
        .json(json!({ "name": "Portrait", "prompt": "On a beach" }))
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("prompt_slot_variants", 2).await;

    Ok(())
}

#[laravel::test]
async fn an_update_keeps_the_variants_slot(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let subject = PromptSlot::factory().create().await?;
    let background = PromptSlot::factory().create().await?;
    let beach = create!(PromptSlotVariant::factory() { prompt_slot: &background, llm: "flux" }).await?;

    app.put(format!("/admin/prompt-slot-variants/{}", beach.id))
        .acting_as(&admin)
        .json(json!({ "prompt_slot_id": subject.id, "name": "Shore", "prompt": "At the shore", "llm": "" }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Shore was saved.");

    app.assert_database_has(
        "prompt_slot_variants",
        json!({ "id": beach.id, "prompt_slot_id": background.id, "name": "Shore", "prompt": "At the shore", "llm": null }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_deletes_a_variant(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let variant = create!(PromptSlotVariant::factory() { name: "Portrait" }).await?;

    app.delete(format!("/admin/prompt-slot-variants/{}", variant.id))
        .acting_as(&admin)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Portrait was deleted.")
        .has_count("variants", 0);

    Ok(())
}
