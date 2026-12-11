<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { Link, router, usePage } from '@inertiajs/vue3';
import { useI18n } from 'vue-i18n';
import { ChevronRight } from 'lucide-vue-next';
import { useWizardStore } from '@/stores/shop/wizard';
import { Button } from '@/components/ui/button';
import ProductCard from '@/components/shop/ProductCard.vue';
import MugCategoryFilter from '@/components/shop/mugs/MugCategoryFilter.vue';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { displayArticles } from '@/lib/catalog';
import { resolveDisplayVariant } from '@/lib/changeArticleSelection';
import type { SharedProps, ShopArticle, ShopArticleType, ShopArticleVariant } from '@/types/shop';

defineOptions({ layout: ShopLayout });

const props = defineProps<{
    articles: ShopArticle[];
}>();

interface ProductCategoryFilterItem {
    id: number | null;
    label: string;
    count: number;
    active: boolean;
    to: string;
}

const { t } = useI18n();
const page = usePage<SharedProps>();
const wizardStore = useWizardStore();

const query = computed(() => new URL(page.url, 'http://localhost').searchParams);

function parseNumberParam(rawValue: string | null) {
    if (!rawValue || !/^\d+$/.test(rawValue)) {
        return null;
    }

    const parsed = Number(rawValue);
    return Number.isSafeInteger(parsed) && parsed > 0 ? parsed : null;
}

const ARTICLE_TYPES: ShopArticleType[] = ['MUG', 'SPOD'];

/** The optional type narrows the grid to one article type; anything else reads as "all types". */
const articleType = computed(() => ARTICLE_TYPES.find((type) => type === query.value.get('type')) ?? null);

// An unknown category or subcategory reads as no filter, as the old page's query cleanup did.
const activeCategory = computed(() => {
    const id = parseNumberParam(query.value.get('category'));
    return page.props.navigation.find((category) => category.id === id) ?? null;
});

const activeSubcategory = computed(() => {
    const id = parseNumberParam(query.value.get('subcategory'));
    return activeCategory.value?.subcategories.find((subcategory) => subcategory.id === id) ?? null;
});

// Drops the parameters that filter nothing from the address, as the old page did.
watch(
    query,
    (params) => {
        const cleaned = new URLSearchParams(params);
        const valid = {
            type: articleType.value,
            category: activeCategory.value?.id,
            subcategory: activeSubcategory.value?.id,
        };
        for (const [name, value] of Object.entries(valid)) {
            if (value == null) cleaned.delete(name);
            else cleaned.set(name, String(value));
        }
        if (cleaned.toString() === params.toString()) return;

        const search = cleaned.toString();
        router.replace({
            url: search ? `/products?${search}` : '/products',
            preserveState: true,
            preserveScroll: true,
        });
    },
    { immediate: true },
);

const categoryId = computed(() => activeCategory.value?.id ?? null);
const subcategoryId = computed(() => activeSubcategory.value?.id ?? null);

function productsUrl(categoryId: number | null = null): string {
    const params = new URLSearchParams();
    if (articleType.value !== null) params.set('type', articleType.value);
    if (categoryId !== null) params.set('category', String(categoryId));
    const search = params.toString();

    return search ? `/products?${search}` : '/products';
}

const filteredArticles = computed(() =>
    displayArticles(props.articles, categoryId.value, subcategoryId.value, articleType.value),
);

const categoryName = computed(() => activeCategory.value?.name ?? null);
const subcategoryName = computed(() => activeSubcategory.value?.name ?? null);
const activeSegmentName = computed(() => subcategoryName.value ?? categoryName.value);

const categoryFilters = computed<ProductCategoryFilterItem[]>(() => [
    {
        id: null,
        label: t('productOverview.filters.all'),
        count: displayArticles(props.articles, null, null, articleType.value).length,
        active: categoryId.value === null,
        to: productsUrl(),
    },
    ...page.props.navigation.map((category) => ({
        id: category.id,
        label: category.name,
        count: displayArticles(props.articles, category.id, null, articleType.value).length,
        active: categoryId.value === category.id,
        to: productsUrl(category.id),
    })),
]);

const resultLabel = computed(() => {
    if (subcategoryName.value) {
        return t('productOverview.results.filteredSubcategory', {
            count: filteredArticles.value.length,
            category: categoryName.value,
            subcategory: subcategoryName.value,
        });
    }

    if (categoryName.value) {
        return t('productOverview.results.filtered', {
            count: filteredArticles.value.length,
            category: categoryName.value,
        });
    }

    return t('productOverview.results.all', { count: filteredArticles.value.length });
});

// Mugs and SPOD articles count their ids separately, so a selection is keyed by type and id.
const selectedVariants = ref<Record<string, number>>({});

function articleKey(article: ShopArticle) {
    return `${article.article_type}-${article.id}`;
}

function getSelectedVariant(article: ShopArticle): ShopArticleVariant | null {
    return resolveDisplayVariant(
        article,
        article.article_type,
        article.id,
        selectedVariants.value[articleKey(article)] ?? null,
    );
}

function selectVariant(article: ShopArticle, variantId: number) {
    selectedVariants.value[articleKey(article)] = variantId;
}

/**
 * An article starts the wizard with the article and its variant already chosen, so the wizard
 * opens behind its (still reachable) product step.
 */
function openProductWizard(article: ShopArticle) {
    const variant = getSelectedVariant(article);
    if (!variant) return;

    wizardStore.selectArticle(article.article_type, article.id, variant.id);
    router.visit('/wizard');
}
</script>

<template>
    <div class="grid gap-5">
        <nav class="flex items-center gap-2 text-sm text-muted-foreground" aria-label="Breadcrumb">
            <Link href="/" class="hover:text-foreground transition-colors">
                {{ t('productOverview.breadcrumb.home') }}
            </Link>
            <ChevronRight class="size-4" />
            <Link href="/products" class="hover:text-foreground transition-colors">
                {{ t('productOverview.breadcrumb.products') }}
            </Link>
            <template v-if="categoryName">
                <ChevronRight class="size-4" />
                <span class="text-foreground">{{ categoryName }}</span>
            </template>
            <template v-if="subcategoryName">
                <ChevronRight class="size-4" />
                <span class="text-foreground">{{ subcategoryName }}</span>
            </template>
        </nav>

        <h1 class="sr-only">{{ activeSegmentName ?? t('productOverview.title') }}</h1>

        <MugCategoryFilter v-if="categoryFilters.length > 1" :filters="categoryFilters" :result-label="resultLabel" />

        <div
            v-if="filteredArticles.length > 0"
            class="grid grid-cols-1 gap-3 pt-1 sm:grid-cols-2 sm:gap-5 md:grid-cols-3 lg:grid-cols-4"
        >
            <ProductCard
                v-for="(article, index) in filteredArticles"
                :key="articleKey(article)"
                :article="article"
                :active-variant="getSelectedVariant(article)"
                :price-cents="article.price"
                :regular-price-cents="article.regular_price"
                :card-index="index"
                @select-variant="selectVariant(article, $event)"
            >
                <template #action>
                    <Button
                        class="w-full"
                        variant="default"
                        size="lg"
                        :disabled="!getSelectedVariant(article)"
                        data-testid="product-open-editor"
                        @click.stop="openProductWizard(article)"
                    >
                        {{
                            getSelectedVariant(article) ? t('productOverview.select') : t('productOverview.unavailable')
                        }}
                    </Button>
                </template>
            </ProductCard>
        </div>

        <div
            v-else
            class="flex min-h-64 flex-col items-center justify-center gap-3 rounded-xl border border-dashed bg-background-soft px-6 py-14 text-center"
        >
            <p class="font-bold text-foreground">{{ t('productOverview.empty') }}</p>
            <p class="max-w-md text-sm leading-relaxed text-muted-foreground">
                {{ t('productOverview.emptyDescription') }}
            </p>
            <Button v-if="categoryId !== null || subcategoryId !== null" as-child variant="outline" size="sm">
                <Link :href="productsUrl()">
                    {{ t('productOverview.filters.all') }}
                </Link>
            </Button>
        </div>
    </div>
</template>
