use std::collections::HashMap;

use laravel::db::seeder;
use laravel::model::create;
use laravel::numeric::Decimal;

use crate::models::{
    ArticleCategory, ArticleSubcategory, CalculationMode, Country, Mug, MugVariant, Price, PrintAspectRatio, Prompt,
    PromptCategory, PromptSlot, PromptSlotVariant, PromptSubcategory, PurchaseActiveRow, SalesActiveRow, Supplier,
    User, Vat,
};

type Subcategories = &'static [(&'static str, Option<&'static str>)];

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // User::factory().count(10).create().await?;

    create!(User::factory() { email: "test@example.com" }).await?;

    create!(User::factory().admin() { email: "admin@example.com" }).await?;

    // Master data as on the production system (2026-12-02); the countries come from a migration.
    let germany = Country::shipping_to("DE").await?.map(|country| country.id);

    let vat = create!(Vat {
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

    let mug_supplier = create!(Supplier {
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
    let mut article_subcategories = HashMap::new();
    for ((name, description, subcategories), position) in article_categories.into_iter().zip(1..) {
        let category = create!(ArticleCategory {
            name,
            description,
            position,
            active: true,
        })
        .await?;
        for (&(name, description), position) in subcategories.iter().zip(1..) {
            let subcategory = create!(ArticleSubcategory {
                article_category_id: category.id,
                name,
                description,
                position,
                active: true,
            })
            .await?;
            article_subcategories.insert(name, subcategory);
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
    let mut prompt_categories_by_name = HashMap::new();
    let mut prompt_subcategories = HashMap::new();
    for ((name, active, subcategories), position) in prompt_categories.into_iter().zip(1..) {
        let category = create!(PromptCategory { name, position, active }).await?;
        for (&(name, description), position) in subcategories.iter().zip(1..) {
            let subcategory = create!(PromptSubcategory {
                prompt_category_id: category.id,
                name,
                description,
                position,
                active: true,
            })
            .await?;
            prompt_subcategories.insert(name, subcategory);
        }
        prompt_categories_by_name.insert(name, category);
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

    // A small priced catalog so the shop is usable after seeding; the production one is imported...
    type Colours = &'static [(&'static str, &'static str, &'static str)];
    let mugs: [(&str, &str, &str, &str, i32, i32, Colours); 3] = [
        (
            "Klassische Tasse Weiß",
            "Die klassische weiße Tasse",
            "Eine klassische weiße Keramiktasse mit 325 ml Füllmenge.",
            "Keramik 300ML",
            420,
            1490,
            &[("Weiß", "#ffffff", "#ffffff"), ("Schwarz", "#ffffff", "#111111")],
        ),
        (
            "Klassische Tasse Bunt",
            "Farbige Innenseite",
            "Eine Keramiktasse mit farbiger Innenseite und weißer Außenseite.",
            "Keramik 300ML",
            520,
            1790,
            &[("Rot", "#e2231a", "#ffffff"), ("Blau", "#1c4fd8", "#ffffff")],
        ),
        (
            "Thermobecher Edelstahl",
            "Hält lange warm",
            "Doppelwandiger Thermobecher aus Edelstahl, spülmaschinenfest.",
            "Thermobecher",
            890,
            2490,
            &[("Silber", "#d9d9d9", "#d9d9d9")],
        ),
    ];
    for ((name, description_short, description_long, subcategory, cost_cents, total_cents, colours), position) in
        mugs.into_iter().zip(1..)
    {
        let subcategory = &article_subcategories[subcategory];
        let price = price(&vat, cost_cents, total_cents).await?;
        let mug = create!(Mug {
            position,
            name,
            description_short,
            description_long,
            active: true,
            article_category_id: subcategory.article_category_id,
            article_subcategory_id: subcategory.id,
            supplier_id: mug_supplier.id,
            price_id: price.id,
            print_aspect_ratio: PrintAspectRatio::Wide,
            height_mm: 95,
            diameter_mm: 82,
            print_template_width_mm: 200,
            print_template_height_mm: 90,
            filling_quantity: "325 ml",
            dishwasher_safe: true,
            document_format_width_mm: 200,
            document_format_height_mm: 90,
            document_format_margin_bottom_mm: 5,
        })
        .await?;
        for (index, &(name, inside_color_code, outside_color_code)) in colours.iter().enumerate() {
            create!(MugVariant {
                mug_id: mug.id,
                name,
                inside_color_code,
                outside_color_code,
                is_default: index == 0,
                active: true,
            })
            .await?;
        }
    }

    let prompts: [(&str, &str, &str, Option<&str>, i32); 3] = [
        (
            "Aquarell-Porträt",
            "A soft watercolor portrait of the uploaded person, pastel colors, white paper.",
            "Art",
            Some("Monet"),
            499,
        ),
        (
            "Comic-Porträt",
            "A bold comic book portrait of the uploaded person, heavy ink lines, halftone.",
            "Comic",
            Some("Cartoon"),
            499,
        ),
        (
            "Ölgemälde",
            "A classical oil painting portrait of the uploaded person, warm studio light.",
            "realistic Painting",
            None,
            699,
        ),
    ];
    for ((title, prompt_text, category, subcategory, total_cents), position) in prompts.into_iter().zip(1..) {
        let price = price(&vat, 100, total_cents).await?;
        create!(Prompt {
            position,
            title,
            prompt_text,
            prompt_category_id: prompt_categories_by_name[category].id,
            prompt_subcategory_id: subcategory.map(|name| prompt_subcategories[name].id),
            price_id: price.id,
            llm,
            active: true,
            archived: false,
        })
        .await?;
    }

    Ok(())
}

/// A gross sales price over a net purchase price, both at the given rate.
async fn price(vat: &Vat, purchase_cents: i32, sales_total_cents: i32) -> laravel::Result<Price> {
    create!(Price {
        purchase_vat_id: vat.id,
        purchase_calculation_mode: CalculationMode::Net,
        purchase_active_row: PurchaseActiveRow::Cost,
        purchase_price_input_cents: purchase_cents,
        purchase_cost_input_cents: 0,
        purchase_cost_percent: Decimal::from(0),
        sales_vat_id: vat.id,
        sales_calculation_mode: CalculationMode::Gross,
        sales_active_row: SalesActiveRow::Total,
        sales_margin_input_cents: 0,
        sales_margin_percent: Decimal::from(0),
        sales_total_input_cents: sales_total_cents,
    })
    .await
}
