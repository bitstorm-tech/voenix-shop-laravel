//! Article requirements that depend on other fields or on whether a price can already exist.

use schemars::{Schema, schema_for};
use serde_json::{Value, json};

use crate::http::handlers::admin::{mugs::MugInput, spod_articles::SpodArticleInput};

fn category_required() -> Value {
    json!({
        "if": { "anyOf": [
            { "required": ["active"], "properties": { "active": { "const": true } } },
            { "required": ["article_subcategory_id"], "properties": { "article_subcategory_id": { "type": "integer" } } }
        ] },
        "then": { "required": ["article_category_id"], "properties": { "article_category_id": { "type": "integer" } } }
    })
}

pub(super) fn spod_article() -> Schema {
    let mut schema = schema_for!(SpodArticleInput);
    schema.insert("allOf".into(), json!([category_required(), {
        "if": { "required": ["active"], "properties": { "active": { "const": true } } },
        "then": { "required": ["default_variant_id"], "properties": { "default_variant_id": { "type": "integer" } } }
    }]));
    schema
}

pub(super) fn mug(creating: bool) -> Schema {
    let mut schema = schema_for!(MugInput);
    let dimensions = [
        "height_mm",
        "diameter_mm",
        "print_template_width_mm",
        "print_template_height_mm",
        "document_format_width_mm",
        "document_format_height_mm",
        "document_format_margin_bottom_mm",
    ];
    let mut complete = json!({ "required": dimensions, "properties": {} });
    let mut no_details = json!({
        "active": { "const": false },
        "dishwasher_safe": { "type": "null" },
        "filling_quantity": { "type": "null" }
    });
    for field in dimensions {
        complete["properties"][field] = json!({ "type": "integer" });
        no_details[field] = json!({ "type": "null" });
    }
    let mut active = json!({
        "required": ["mug_variants"],
        "properties": {
            "mug_variants": { "contains": { "required": ["active"], "properties": { "active": { "const": true } } } }
        }
    });
    if creating {
        active["required"] = json!(["mug_variants", "price"]);
        active["properties"]["price"] = json!({ "type": "object" });
    }
    schema.insert(
        "allOf".into(),
        json!([
            category_required(),
            { "anyOf": [{ "properties": no_details }, complete] },
            {
                "if": { "required": ["active"], "properties": { "active": { "const": true } } },
                "then": active
            },
            { "properties": { "mug_variants": {
                "if": { "minItems": 1 },
                "then": {
                    "contains": { "required": ["is_default"], "properties": { "is_default": { "const": true } } },
                    "maxContains": 1
                }
            } } }
        ]),
    );
    schema
}
