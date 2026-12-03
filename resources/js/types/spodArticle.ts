import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { CalculatedPrice } from '@/types/price';
import type { SpodEnvironment } from '@/types/productionDestination';
import type { Supplier } from '@/types/supplier';

/** Decimals arrive as strings, e.g. `"35.00"`, so the percentages show as the sync stored them. */
export interface PrintFrame {
    left_pct: string;
    top_pct: string;
    width_pct: string;
    height_pct: string;
}

/** Everything but `active`, the category, the price and the default variant is written by a sync run. */
export interface SpodArticle {
    id: number;
    position: number;
    name: string;
    description_short: string;
    description_long: string;
    active: boolean;
    article_category_id: number | null;
    article_subcategory_id: number | null;
    supplier_id: number;
    price_id: number | null;
    production_destination_id: number;
    environment: SpodEnvironment;
    spreadconnect_article_id: string;
    synced_at: string;
    missing_since: string | null;
    product_type_id: number;
    product_type_name: string;
    hotspot: string | null;
    print_mask: string | null;
    size_chart_image_filename: string | null;
}

export interface SpodArticleListItem extends SpodArticle {
    article_category: ArticleCategory | null;
    article_subcategory: ArticleSubcategory | null;
    supplier: Supplier;
    spod_variants_count: number;
    price: CalculatedPrice | null;
    example_image_filename: string | null;
}

export interface SpodImage {
    id: number;
    role: 'LISTING' | 'MOCKUP';
    position: number;
    filename: string;
}

export interface SpodAppearance {
    id: number;
    spreadconnect_appearance_id: number;
    color_name: string;
    color_hex: string;
    position: number;
    spod_images: SpodImage[];
}

export interface SpodVariant {
    id: number;
    spod_appearance_id: number;
    size_label: string;
    product_type_id: number;
    size_id: number;
    spreadconnect_variant_id: string;
    sku: string | null;
    is_default: boolean;
    active: boolean;
}

export interface SpodSizeMeasurements {
    size: string;
    measurements: { name: string; value_mm: string }[];
}

export interface EditableSpodArticle extends SpodArticle {
    supplier: Supplier;
    spod_appearances: SpodAppearance[];
    spod_variants: SpodVariant[];
    print_frame: PrintFrame | null;
    size_measurements: SpodSizeMeasurements[];
}
