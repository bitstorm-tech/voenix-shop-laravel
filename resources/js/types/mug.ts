import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { CalculatedPrice } from '@/types/price';
import type { Supplier } from '@/types/supplier';

export type PrintAspectRatio = '16:9' | '1:1';

export interface MugVariant {
    id: number;
    mug_id: number;
    name: string;
    inside_color_code: string;
    outside_color_code: string;
    is_default: boolean;
    active: boolean;
    example_image_filename: string | null;
}

/** The details from `height_mm` on are all set or all `null`; only `filling_quantity` is optional within. */
export interface Mug {
    id: number;
    position: number;
    name: string;
    description_short: string;
    description_long: string;
    active: boolean;
    article_category_id: number | null;
    article_subcategory_id: number | null;
    supplier_id: number | null;
    supplier_article_name: string | null;
    supplier_article_number: string | null;
    price_id: number | null;
    print_aspect_ratio: PrintAspectRatio;
    height_mm: number | null;
    diameter_mm: number | null;
    print_template_width_mm: number | null;
    print_template_height_mm: number | null;
    filling_quantity: string | null;
    dishwasher_safe: boolean | null;
    document_format_width_mm: number | null;
    document_format_height_mm: number | null;
    document_format_margin_bottom_mm: number | null;
}

/** Variants come with the default first, then the oldest. */
export interface MugListItem extends Mug {
    article_category: ArticleCategory | null;
    article_subcategory: ArticleSubcategory | null;
    supplier: Supplier | null;
    mug_variants: MugVariant[];
    price: CalculatedPrice | null;
}

/** Variants come with the default first, then by name. */
export interface EditableMug extends Mug {
    mug_variants: MugVariant[];
}

/** What the variant dialog edits; the editor keeps the id next to it. */
export type MugVariantFormValue = Omit<MugVariant, 'id' | 'mug_id'>;
