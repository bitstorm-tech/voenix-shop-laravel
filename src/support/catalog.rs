use std::collections::HashMap;

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{Mug, MugVariant, Prompt, SpodArticle, SpodVariant};
use crate::support::pricing;

/// The kinds of article the shop sells. Mugs and SPOD articles count their ids separately, so an
/// article or a variant is only identified together with its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArticleType {
    Mug,
    Spod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VariantRef {
    pub article_type: ArticleType,
    pub id: i64,
}

impl VariantRef {
    pub fn new(article_type: ArticleType, id: i64) -> Self {
        Self { article_type, id }
    }
}

/// What the cart may know about one variant, all current master data. It can be bought when the
/// article and the variant are active and the article has a price; the price is the effective gross
/// sales total, a discount already subtracted. A SPOD variant must also be in stock at the partner.
#[derive(Clone, Debug)]
pub struct CatalogVariant {
    pub article_type: ArticleType,
    pub article_id: i64,
    pub article_name: String,
    pub variant_name: String,
    pub outside_color_code: Option<String>,
    pub inside_color_code: Option<String>,
    pub gross_price_cents: Option<i64>,
    pub sales_vat_percent: Option<i32>,
    pub production: ProductionSpec,
    /// Today's supplier, the one production routes the line to; `None` while none is assigned.
    pub supplier_id: Option<i64>,
    /// The partner's ids a SPOD order line is made of; `None` for a mug.
    pub spod_product: Option<SpodProduct>,
    is_active: bool,
}

/// What the print-on-demand partner calls one size of one colour of one product.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpodProduct {
    pub product_type_id: i64,
    pub appearance_id: i64,
    pub size_id: i64,
}

/// What production lays a print out from, as an order snapshots it: a mug's print and document
/// dimensions, a SPOD article's print area.
#[derive(Clone, Debug, Default)]
pub struct ProductionSpec {
    pub supplier_article_number: Option<String>,
    pub print_template_width_mm: Option<i32>,
    pub print_template_height_mm: Option<i32>,
    pub document_format_width_mm: Option<i32>,
    pub document_format_height_mm: Option<i32>,
    pub document_format_margin_bottom_mm: Option<i32>,
    pub spod_hotspot: Option<String>,
}

impl CatalogVariant {
    /// The price a purchasable variant is sold at; `None` when it cannot be bought.
    pub fn purchase_price(&self) -> Option<i64> {
        self.gross_price_cents.filter(|_| self.is_active)
    }

    pub fn is_purchasable(&self) -> bool {
        self.purchase_price().is_some()
    }
}

/// Resolves the variants with one query per article type and one batched price lookup; unknown
/// variants are absent.
pub async fn find(variants: &[VariantRef]) -> laravel::Result<HashMap<VariantRef, CatalogVariant>> {
    let ids_of = |article_type| {
        variants
            .iter()
            .filter(|variant| variant.article_type == article_type)
            .map(|variant| variant.id)
            .collect::<Vec<_>>()
    };
    let mug_variants = MugVariant::query()
        .filter(MugVariant::id.is_in(ids_of(ArticleType::Mug)))
        .with(MugVariant::mug)
        .get()
        .await?;
    let spod_variants = SpodVariant::query()
        .filter(SpodVariant::id.is_in(ids_of(ArticleType::Spod)))
        .with((SpodVariant::spod_article, SpodVariant::spod_appearance))
        .get()
        .await?;
    let price_ids: Vec<i64> = mug_variants
        .iter()
        .filter_map(|variant| variant.mug.price_id)
        .chain(spod_variants.iter().filter_map(|variant| variant.spod_article.price_id))
        .collect();
    let prices = pricing::find(&price_ids).await?;
    let price = |price_id: Option<i64>| price_id.and_then(|id| prices.get(&id));

    let mugs = mug_variants.into_iter().map(|variant| {
        let mug: &Mug = &variant.mug;
        let resolved = CatalogVariant {
            article_type: ArticleType::Mug,
            article_id: mug.id,
            article_name: mug.name.clone(),
            variant_name: variant.name.clone(),
            outside_color_code: Some(variant.outside_color_code.clone()),
            inside_color_code: Some(variant.inside_color_code.clone()),
            gross_price_cents: price(mug.price_id).map(|price| price.sales_total.gross),
            sales_vat_percent: price(mug.price_id).map(|price| price.sales_vat_percent),
            production: ProductionSpec {
                supplier_article_number: mug.supplier_article_number.clone(),
                print_template_width_mm: mug.print_template_width_mm,
                print_template_height_mm: mug.print_template_height_mm,
                document_format_width_mm: mug.document_format_width_mm,
                document_format_height_mm: mug.document_format_height_mm,
                document_format_margin_bottom_mm: mug.document_format_margin_bottom_mm,
                spod_hotspot: None,
            },
            supplier_id: mug.supplier_id,
            spod_product: None,
            is_active: mug.active && variant.active,
        };
        (VariantRef::new(ArticleType::Mug, variant.id), resolved)
    });
    let spod = spod_variants.into_iter().map(|variant| {
        let article: &SpodArticle = &variant.spod_article;
        let resolved = CatalogVariant {
            article_type: ArticleType::Spod,
            article_id: article.id,
            article_name: article.name.clone(),
            variant_name: spod_variant_name(&variant.spod_appearance.color_name, &variant.size_label),
            outside_color_code: None,
            inside_color_code: None,
            gross_price_cents: price(article.price_id).map(|price| price.sales_total.gross),
            sales_vat_percent: price(article.price_id).map(|price| price.sales_vat_percent),
            production: ProductionSpec {
                spod_hotspot: article.hotspot.clone(),
                ..ProductionSpec::default()
            },
            supplier_id: Some(article.supplier_id),
            spod_product: Some(SpodProduct {
                product_type_id: variant.product_type_id,
                appearance_id: variant.spod_appearance.spreadconnect_appearance_id,
                size_id: variant.size_id,
            }),
            // A variant the partner has no stock of is sold like an inactive one: not at all...
            is_active: article.active && variant.active && variant.is_in_stock(),
        };
        (VariantRef::new(ArticleType::Spod, variant.id), resolved)
    });

    Ok(mugs.chain(spod).collect())
}

/// The display name of a SPOD variant, composed in this one place: `"Black / M"`.
pub fn spod_variant_name(color_name: &str, size_label: &str) -> String {
    format!("{color_name} / {size_label}")
}

/// The effective gross sales price of a prompt that is active, not archived and priced; `None`
/// otherwise, never `0`, which a shop may legitimately charge. Categories are not asked: a prompt
/// of a hidden category stays buyable by id.
pub async fn prompt_price(prompt_id: i64) -> laravel::Result<Option<i64>> {
    let price_id = Prompt::query()
        .filter(Prompt::id.eq(prompt_id) & Prompt::active.eq(true) & Prompt::archived.eq(false))
        .value(Prompt::price_id)
        .await?
        .flatten();
    let Some(price_id) = price_id else {
        return Ok(None);
    };

    Ok(pricing::find(&[price_id])
        .await?
        .remove(&price_id)
        .map(|price| price.sales_total.gross))
}
