import { appearanceOf, isMug } from '@/lib/catalog';
import { mugVariantExampleImageUrl } from '@/lib/mugVariantExampleImage';
import { spodListingImageUrl, spodMockupImageUrl, spodSizeChartImageUrl } from '@/lib/spodImages';
import type {
    MugVariant,
    PrintFrame,
    ShopArticle,
    ShopMug,
    ShopSpodArticle,
    SpodSizeMeasurements,
    SpodVariant,
} from '@/types/shop';

/**
 * What every variant contributes to the editor, whatever the article is made of.
 * `exampleImageUrl` is the catalog photo of the variant: a mug variant's own example image, or
 * the first listing image of a SPOD variant's colour.
 */
interface EditorArticleVariantBase {
    id: number;
    name: string;
    isDefault: boolean;
    exampleImageUrl: string | null;
}

/** A mug variant is two colours: the outside and the inside of the cup. */
export interface EditorMugVariant extends EditorArticleVariantBase {
    type: 'MUG';
    outsideColorCode: string;
    insideColorCode: string;
}

/** A SPOD variant is one colour in one size - the two halves the picker offers separately. */
export interface EditorSpodVariant extends EditorArticleVariantBase {
    type: 'SPOD';
    appearanceId: number;
    colorName: string;
    colorHex: string;
    size: string;
    /** The plain product photo of the colour the print frame is laid over; `null` when SPOD has none. */
    mockupImageUrl: string | null;
}

export type EditorArticleVariant = EditorMugVariant | EditorSpodVariant;

/**
 * The rectangle the design is printed in. `aspectRatio` is the one field the editor really works
 * with; the millimetres exist only where the article is described in millimetres (a mug's document
 * format). A SPOD article is described by a ratio alone, so its millimetres are `null`.
 */
export interface EditorPrintArea {
    aspectRatio: number;
    documentFormatWidthMm: number | null;
    documentFormatHeightMm: number | null;
}

interface EditorArticleBase {
    id: number;
    name: string;
    descriptionShort: string;
    price: number;
    /** The price before the discount, in integer cents; `null` when the article has no price discount. */
    regularPrice: number | null;
    printArea: EditorPrintArea | null;
}

export interface EditorMugArticle extends EditorArticleBase {
    type: 'MUG';
    variants: EditorMugVariant[];
}

export interface EditorSpodArticle extends EditorArticleBase {
    type: 'SPOD';
    /** What kind of product it is ("Men's Tee", "Tote Bag"), as SPOD names it. */
    productTypeName: string;
    /** Where the design sits on the mockup photo, in percent of the photo (measured by the sync). */
    printFrame: PrintFrame;
    /** What the product shows of the frame, as a mask image over it; `null` when all of it. */
    printMask: string | null;
    sizeChartImageUrl: string | null;
    sizeMeasurements: SpodSizeMeasurements[];
    variants: EditorSpodVariant[];
}

/**
 * The article as the editor sees it: the storefront article reduced to what a canvas needs, as one
 * discriminated union over `type`. The editor never touches the catalog DTOs directly, so a new
 * article type is one adapter plus the branches that really differ.
 */
export type EditorArticle = EditorMugArticle | EditorSpodArticle;

export function toEditorMugArticle(mug: ShopMug): EditorMugArticle {
    const width = mug.mug_details.document_format_width_mm;
    const height = mug.mug_details.document_format_height_mm;

    return {
        id: mug.id,
        type: 'MUG',
        name: mug.name,
        descriptionShort: mug.description_short,
        price: mug.price,
        regularPrice: mug.regular_price,
        printArea:
            width != null && height != null && width > 0 && height > 0
                ? {
                      aspectRatio: width / height,
                      documentFormatWidthMm: width,
                      documentFormatHeightMm: height,
                  }
                : null,
        variants: mug.variants.map(toEditorMugVariant),
    };
}

export function toEditorSpodArticle(article: ShopSpodArticle): EditorSpodArticle {
    const { width_pct: widthPct, height_pct: heightPct } = article.print_frame;
    const aspectRatio = widthPct > 0 && heightPct > 0 ? widthPct / heightPct : 1;

    return {
        id: article.id,
        type: 'SPOD',
        name: article.name,
        descriptionShort: article.description_short,
        price: article.price,
        regularPrice: article.regular_price,
        // SPOD mockups are square (1000 × 1000), so widthPct / heightPct is the print area's ratio;
        // millimetres are not part of SPOD's contract.
        printArea: { aspectRatio, documentFormatWidthMm: null, documentFormatHeightMm: null },
        productTypeName: article.product_type_name,
        printFrame: article.print_frame,
        printMask: article.print_mask ?? null,
        sizeChartImageUrl: article.size_chart_image_filename
            ? spodSizeChartImageUrl(article.size_chart_image_filename, 1000)
            : null,
        sizeMeasurements: article.size_measurements,
        variants: article.variants.map((variant) => toEditorSpodVariant(article, variant)),
    };
}

export function toEditorArticle(article: ShopArticle): EditorArticle {
    return isMug(article) ? toEditorMugArticle(article) : toEditorSpodArticle(article);
}

export function toEditorMugVariant(variant: MugVariant): EditorMugVariant {
    return {
        id: variant.id,
        type: 'MUG',
        name: variant.name,
        outsideColorCode: variant.outside_color_code,
        insideColorCode: variant.inside_color_code,
        isDefault: variant.is_default,
        exampleImageUrl: variant.example_image_filename
            ? mugVariantExampleImageUrl(variant.example_image_filename, 200)
            : null,
    };
}

export function toEditorSpodVariant(article: ShopSpodArticle, variant: SpodVariant): EditorSpodVariant {
    const appearance = appearanceOf(article, variant);

    return {
        id: variant.id,
        type: 'SPOD',
        name: variant.name,
        appearanceId: variant.appearance_id,
        colorName: appearance.color_name,
        colorHex: appearance.color_hex,
        size: variant.size,
        isDefault: variant.is_default,
        exampleImageUrl: appearance.listing_image_filenames[0]
            ? spodListingImageUrl(appearance.listing_image_filenames[0], 200)
            : null,
        mockupImageUrl: appearance.mockup_image_filename
            ? spodMockupImageUrl(appearance.mockup_image_filename, 1000)
            : null,
    };
}

/**
 * The variant of an article by id, adapted for the editor. It answers `null` for an id the article
 * does not offer, so a stale draft shows the invalid-context state instead of an empty canvas.
 */
export function toEditorArticleVariant(article: ShopArticle, variantId: number): EditorArticleVariant | null {
    const variant = article.variants.find((item) => item.id === variantId);
    if (!variant) {
        return null;
    }

    // The variant comes out of this article's own list, so the article's type names it.
    return isMug(article)
        ? toEditorMugVariant(variant as MugVariant)
        : toEditorSpodVariant(article, variant as SpodVariant);
}
