import type { PromotionDiscountType } from '@/types/promotion';

/** The article types the shop sells. Mugs and SPOD articles count their ids separately. */
export type ShopArticleType = 'MUG' | 'SPOD';

/** One mug variant a customer can order; the storefront never receives an inactive one. */
export interface MugVariant {
    id: number;
    name: string;
    outside_color_code: string;
    inside_color_code: string;
    is_default: boolean;
    example_image_filename: string | null;
}

export interface MugDetails {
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

interface ShopArticleBase {
    id: number;
    position: number;
    name: string;
    description_short: string;
    description_long: string;
    category_id: number;
    subcategory_id: number | null;
    /** What the customer pays, gross, in cents. */
    price: number;
    /** The price before the discount; `null` for an article without one. */
    regular_price: number | null;
}

export interface ShopMug extends ShopArticleBase {
    article_type: 'MUG';
    mug_details: MugDetails;
    variants: MugVariant[];
}

/** One colour of a SPOD article; the first listing image is the one a single picture shows. */
export interface SpodAppearance {
    id: number;
    color_name: string;
    color_hex: string;
    mockup_image_filename: string | null;
    listing_image_filenames: string[];
}

/** A colour in a size; `name` is the composed `"Black / M"`. */
export interface SpodVariant {
    id: number;
    name: string;
    appearance_id: number;
    size: string;
    is_default: boolean;
}

/** The rectangle of the mockup the design is placed in, in percent of the mockup. */
export interface PrintFrame {
    left_pct: number;
    top_pct: number;
    width_pct: number;
    height_pct: number;
}

export interface SpodSizeMeasurements {
    size: string;
    measurements: { name: string; value_mm: number }[];
}

export interface ShopSpodArticle extends ShopArticleBase {
    article_type: 'SPOD';
    product_type_name: string;
    size_chart_image_filename: string | null;
    size_measurements: SpodSizeMeasurements[];
    print_frame: PrintFrame;
    /** A PNG data URL stretched over the frame, opaque where the design is seen. */
    print_mask: string | null;
    appearances: SpodAppearance[];
    variants: SpodVariant[];
}

export type ShopArticle = ShopMug | ShopSpodArticle;
export type ShopArticleVariant = MugVariant | SpodVariant;

export interface NavigationSubcategory {
    id: number;
    name: string;
    example_image_filename: string | null;
    position: number;
}

/** One category of the storefront navigation; only categories with a visible article are listed. */
export interface NavigationCategory {
    id: number;
    name: string;
    position: number;
    subcategories: NavigationSubcategory[];
}

export interface ShopPromptLevel {
    id: number;
    name: string;
    position: number;
}

/** A style a customer can pick; only visible prompts are listed. */
export interface ShopPrompt {
    id: number;
    position: number;
    title: string;
    category: ShopPromptLevel;
    subcategory: ShopPromptLevel | null;
    example_image_filename: string | null;
    /** Gross cents, null for a free style. */
    price: number | null;
    regular_price: number | null;
}

/** One cart line: the prices are snapshots, names and availability current master data. */
export interface CartLine {
    id: number;
    article_type: ShopArticleType;
    article_id: number;
    variant_id: number;
    article_name: string;
    variant_name: string;
    outside_color_code: string | null;
    inside_color_code: string | null;
    available: boolean;
    price: number;
    quantity: number;
    image_id: number;
    prompt_id: number | null;
    prompt_price: number;
}

export interface AppliedPromotion {
    id: number;
    name: string;
    promotion_code: string;
    discount_type: PromotionDiscountType;
    discount_value: string;
}

/** The recalculated cart; `id` is `null` while the visitor has none. Shipping comes at checkout. */
export interface CartView {
    id: number | null;
    items: CartLine[];
    subtotal: number;
    discount_amount: number;
    total: number;
    total_items: number;
    applied_promotion: AppliedPromotion | null;
}

/** The props every page receives from `HandleInertiaRequests`. */
export interface SharedProps {
    [key: string]: unknown;
    auth: {
        user: {
            email: string;
            /** From the shipping address of the profile. */
            first_name: string | null;
            is_admin: boolean;
            is_supplier: boolean;
        } | null;
    };
    cart_items_count: number;
    navigation: NavigationCategory[];
    name: string;
    /** For the layout to show, such as after an expired form. */
    notice: string | null;
    status: string | null;
}
