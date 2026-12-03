use laravel::db::seeder;
use laravel::model::create;

use crate::models::{
    ArticleCategory, ArticleSubcategory, Country, PromptCategory, PromptSlot, PromptSlotVariant, PromptSubcategory,
    Supplier, User, Vat,
};

type Subcategories = &'static [(&'static str, Option<&'static str>)];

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

    // Master data as on the production system (2026-12-02).
    let mut germany = None;
    for (name, code, shipping_cost_cents, free_shipping_threshold_cents) in [
        ("Germany", "DE", 599, 5000),
        ("France", "FR", 799, 10000),
        ("Italy", "IT", 799, 10000),
        ("Austria", "AT", 699, 7500),
        ("Belgium", "BE", 699, 7500),
        ("Netherlands", "NL", 699, 7500),
        ("Spain", "ES", 799, 10000),
        ("Sweden", "SE", 699, 7500),
    ] {
        let country = create!(Country {
            name,
            code,
            shipping_cost_cents,
            free_shipping_threshold_cents,
        })
        .await?;
        if code == "DE" {
            germany = Some(country.id);
        }
    }

    create!(Vat {
        name: "MWST Germany Standard",
        percent: 19,
        is_default: true,
    })
    .await?;
    create!(Vat {
        name: "MWST Germany reduziert",
        percent: 7,
        description: "Für Gemüse",
        is_default: false,
    })
    .await?;

    create!(Supplier {
        name: "LöffLeR - TASSEN-BEDRUCKEN24.DE",
        title: "Herr",
        first_name: "Klaus",
        last_name: "Löffler",
        street: "Jahnstraße",
        house_number: "19",
        city: "Monheim",
        postal_code: "86653",
        country_id: germany,
        phone_number1: "0049 9091 9072880",
        email: "loeffler@tassen-bedrucken24.de",
        website: "https://www.tassen-bedrucken24.de/",
    })
    .await?;
    create!(Supplier { name: "Spreadshirt" }).await?;

    // Example images are left out: their files exist only on the production system.
    let article_categories: [(&str, Option<&str>, Subcategories); 10] = [
        (
            "Tassen",
            Some("Tassen gesamt"),
            &[
                ("Metall 300ML", None),
                ("Emaille 330ML", None),
                ("Keramik 420ML", None),
                ("Metall 330ML", None),
                ("Keramik 200ML", None),
                ("Keramik 300ML", Some(".")),
            ],
        ),
        (
            "Thermobehälter",
            Some("Metall"),
            &[
                ("Thermoflasche", Some("Themoflasche")),
                ("Thermobecher", Some("Thermobecher")),
            ],
        ),
        ("Edelstahlflache", Some("Edelstahltrinkflasche"), &[]),
        (
            "Digital Products",
            Some("Virtual products like credits and gift cards"),
            &[],
        ),
        (
            "Kinder",
            None,
            &[("Spielzeug", None), ("Bekleidung", None), ("Baby", None)],
        ),
        (
            "Bekleidung",
            None,
            &[
                ("T-Shirts", None),
                ("Hoodies", None),
                ("Tank Tops", None),
                ("Badelatschen", None),
            ],
        ),
        (
            "Taschen & Rucksäcke",
            None,
            &[
                ("Rucksäcke & Turnbeutel", None),
                ("Laptoptaschen", None),
                ("Etuis & Täschchen", None),
            ],
        ),
        (
            "Wohnen & Deko",
            None,
            &[
                ("Poster", None),
                ("Gerahmte Poster", None),
                ("Kissen", None),
                ("Weihnachtsdeko", None),
            ],
        ),
        (
            "Küche & Haushalt",
            None,
            &[
                ("Schürzen", None),
                ("Flaschen & Dosen", None),
                ("Untersetzer & Magnete", None),
            ],
        ),
        (
            "Accessoires",
            None,
            &[
                ("Sticker & Aufkleber", None),
                ("Puzzles", None),
                ("Mousepads", None),
                ("Haustiere", None),
            ],
        ),
    ];
    for ((name, description, subcategories), position) in article_categories.into_iter().zip(1..) {
        let category = create!(ArticleCategory {
            name,
            description,
            position,
            active: true,
        })
        .await?;
        for (&(name, description), position) in subcategories.iter().zip(1..) {
            create!(ArticleSubcategory {
                article_category_id: category.id,
                name,
                description,
                position,
                active: true,
            })
            .await?;
        }
    }

    let prompt_categories: [(&str, bool, Subcategories); 11] = [
        ("Cinematic", true, &[]),
        ("Bizarre", true, &[]),
        ("Review", true, &[]),
        ("Comic", true, &[("Cartoon", Some("sfadf"))]),
        (
            "Art",
            true,
            &[
                ("Monet", None),
                ("Van Gogh", None),
                ("Frida", None),
                ("Munch", None),
                ("Kandinski", None),
                ("Picasso", None),
                ("Dali", None),
                ("Magritte", None),
                ("Warhol", None),
                ("Basquiat", None),
                ("Haring", None),
                ("Degas", None),
            ],
        ),
        ("realistic Painting", true, &[]),
        ("Future", true, &[]),
        ("Christmas", true, &[]),
        ("Figures", true, &[]),
        ("TBD", true, &[]),
        ("Valentinstag", false, &[]),
    ];
    for ((name, active, subcategories), position) in prompt_categories.into_iter().zip(1..) {
        let category = create!(PromptCategory { name, position, active }).await?;
        for (&(name, description), position) in subcategories.iter().zip(1..) {
            create!(PromptSubcategory {
                prompt_category_id: category.id,
                name,
                description,
                position,
                active: true,
            })
            .await?;
        }
    }

    let llm = "gemini-2.5-flash-image-preview";
    let prompt_slots: [(&str, &[(&str, &str)]); 6] = [
        (
            "Standard Anfang",
            &[(
                "Anfangtext",
                "Apply the following transformation consistently to every visible human, animal, and environmental subject in the uploaded image, without exception. ",
            )],
        ),
        ("Format Layout", &[]),
        ("STYLE", &[]),
        (
            "Expand Full",
            &[(
                "Expand full",
                "When the output canvas is wider than the uploaded photo, analyze the content and subject of the original image and extend the scene logically to the left and right. Use elements, style, and perspective consistent with the main image to create a seamless horizontal expansion of the background and environment. This extension must visually match the original setting in texture, tone, and stylization — as if the photo were just a cropped portion of a wider, continuous illustration. Avoid blank spaces, generic gradients, or stylistically disconnected fill. The final image should appear complete and naturally composed across the full width.",
            )],
        ),
        (
            "Optimize Output",
            &[(
                "IMPORTANT_NO_FF00FF#1",
                "Important constraint: Do not use the color #ff00ff (pure magenta / RGB 255,0,255) anywhere in the content of the image itself. This color is strictly reserved for layout control elements such as frame boundaries, masks, or cropping guides, and must not appear in the subject, background, transitions, shadows, reflections, or any artistic effects. If a visual gap or undefined area is detected, it must be filled using neutral tones that match the scene instead. The presence of #ff00ff in unintended areas will break downstream processing.\n",
            )],
        ),
        (
            "Visual Backgroud",
            &[
                (
                    "Hintergrundfüllung",
                    "Analysiere das Fotoformat. Wenn Du das Visual generierst, fülle den gesamten Hintergrund  mit dem vorher analysierten Fotoformat mit schönen Details",
                ),
                (
                    "Wald Background",
                    "der Hintergrund soll ein schöner Wald sein, in dem eine Hütte  und ein positives Gefühl dargestellt wird. Betrachte alle schwarzen  Flächen als auszufüllendes Bild-",
                ),
            ],
        ),
    ];
    for ((name, variants), position) in prompt_slots.into_iter().zip(1..) {
        let slot = create!(PromptSlot { name, position }).await?;
        for &(name, prompt) in variants {
            create!(PromptSlotVariant {
                prompt_slot_id: slot.id,
                name,
                prompt,
                llm,
            })
            .await?;
        }
    }

    Ok(())
}
