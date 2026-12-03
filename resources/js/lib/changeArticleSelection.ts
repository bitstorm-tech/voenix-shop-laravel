import type { ShopArticleType } from '@/types/shop';

type Selectable = { article_type: ShopArticleType; id: number; variants: { id: number; is_default: boolean }[] };

/** "The default one, otherwise the first one" is a rule about the variant list, not about the article type. */
export function resolveDefaultVariant<A extends Selectable>(article: A): A['variants'][number] | null {
    return article.variants.find((variant) => variant.is_default) ?? article.variants[0] ?? null;
}

/** The selected variant when this is the selected article, else the default. Ids count per type. */
export function resolveDisplayVariant<A extends Selectable>(
    article: A,
    selectedArticleType: ShopArticleType | null,
    selectedArticleId: number | null,
    selectedVariantId: number | null,
): A['variants'][number] | null {
    if (
        article.article_type === selectedArticleType &&
        article.id === selectedArticleId &&
        selectedVariantId !== null
    ) {
        const selectedVariant = article.variants.find((variant) => variant.id === selectedVariantId);
        if (selectedVariant) return selectedVariant;
    }

    return resolveDefaultVariant(article);
}
