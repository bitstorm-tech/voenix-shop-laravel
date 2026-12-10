import { mugVariantExampleImageUrl } from '@/lib/mugVariantExampleImage';
import { spodListingImageUrl } from '@/lib/spodImages';
import type {
    MugVariant,
    ShopArticle,
    ShopArticleType,
    ShopArticleVariant,
    ShopMug,
    ShopSpodArticle,
    SpodAppearance,
    SpodVariant,
} from '@/types/shop';

export function isMug(article: ShopArticle): article is ShopMug {
    return article.article_type === 'MUG';
}

export function isSpodArticle(article: ShopArticle): article is ShopSpodArticle {
    return article.article_type === 'SPOD';
}

/** Mugs and SPOD articles count their ids separately, so an article is found by type and id. */
export function findArticle(
    articles: readonly ShopArticle[],
    articleType: ShopArticleType,
    id: number,
): ShopArticle | undefined {
    return articles.find((article) => article.article_type === articleType && article.id === id);
}

/** The colour of a SPOD variant; the backend lists the colour of every variant it sends. */
export function appearanceOf(article: ShopSpodArticle, variant: SpodVariant): SpodAppearance {
    return article.appearances.find((appearance) => appearance.id === variant.appearance_id)!;
}

/** The catalog photo URLs of a variant: a mug variant's example image, or a SPOD colour's listing images. */
export function variantPhotoUrls(article: ShopArticle, variant: ShopArticleVariant): string[] {
    if (isMug(article)) {
        const filename = (variant as MugVariant).example_image_filename;
        return filename ? [mugVariantExampleImageUrl(filename, 400)] : [];
    }

    return appearanceOf(article, variant as SpodVariant).listing_image_filenames.map((filename) =>
        spodListingImageUrl(filename, 400),
    );
}

export function variantPhotoUrl(article: ShopArticle, variant: ShopArticleVariant): string | null {
    return variantPhotoUrls(article, variant)[0] ?? null;
}

/**
 * The list a grid renders: filtered by navigation and optionally by type, ordered by position while
 * nothing is filtered and alphabetically once something is.
 */
export function displayArticles(
    articles: readonly ShopArticle[],
    categoryId: number | null,
    subcategoryId: number | null = null,
    articleType: ShopArticleType | null = null,
): ShopArticle[] {
    const filtered = categoryId !== null || subcategoryId !== null;

    return articles
        .filter(
            (article) =>
                (categoryId === null || article.category_id === categoryId) &&
                (subcategoryId === null || article.subcategory_id === subcategoryId) &&
                (articleType === null || article.article_type === articleType),
        )
        .sort((a, b) =>
            filtered ? a.name.localeCompare(b.name) || a.id - b.id : a.position - b.position || a.id - b.id,
        );
}
