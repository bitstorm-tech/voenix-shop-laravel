import { computed } from 'vue';
import { router, usePage } from '@inertiajs/vue3';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';

export const WITHOUT_CATEGORY = 'none';
export const WITHOUT_SUBCATEGORY = 'none';

export const ARTICLE_STATUS_FILTERS = ['all', 'active', 'inactive'] as const;
export type ArticleStatusFilter = (typeof ARTICLE_STATUS_FILTERS)[number];
export type ArticleCategoryFilter = number | typeof WITHOUT_CATEGORY | null;
export type ArticleSubcategoryFilter = number | typeof WITHOUT_SUBCATEGORY | null;

type FilterKey = 'category' | 'subcategory' | 'status' | 'name';

export interface AdminArticleListFilterCriteria {
    categoryId: ArticleCategoryFilter;
    subcategoryId: ArticleSubcategoryFilter;
    status: ArticleStatusFilter;
    name: string;
}

/** What the filters read of a row: mugs and SPOD articles share these columns. */
export interface FilterableArticle {
    name: string;
    active: boolean;
    article_category_id: number | null;
    article_subcategory_id: number | null;
}

export interface UseAdminArticleListFiltersOptions<T extends FilterableArticle> {
    articles: () => readonly T[];
    categories: () => readonly ArticleCategory[];
    subcategories: () => readonly ArticleSubcategory[];
}

function parseEntityId(value: string | null): number | null {
    if (value === null || !/^\d+$/.test(value)) {
        return null;
    }

    const id = Number(value);
    return Number.isSafeInteger(id) && id > 0 ? id : null;
}

/** The filters live in the page URL, so a reload or a shared link shows the same selection. */
export function useAdminArticleListFilters<T extends FilterableArticle>(options: UseAdminArticleListFiltersOptions<T>) {
    const page = usePage();
    const query = computed(() => new URL(page.url, window.location.origin).searchParams);

    function queryValue(key: FilterKey): string | null {
        const value = query.value.get(key);
        return value === null || value === '' ? null : value;
    }

    const categoryId = computed<ArticleCategoryFilter>(() => {
        const raw = queryValue('category');
        if (raw === WITHOUT_CATEGORY) {
            return WITHOUT_CATEGORY;
        }

        const id = parseEntityId(raw);
        return id !== null && options.categories().some((category) => category.id === id) ? id : null;
    });

    const subcategoryOptions = computed(() => {
        if (typeof categoryId.value !== 'number') {
            return [];
        }

        return options.subcategories().filter((subcategory) => subcategory.article_category_id === categoryId.value);
    });

    const subcategoryId = computed<ArticleSubcategoryFilter>(() => {
        if (typeof categoryId.value !== 'number') {
            return null;
        }

        const raw = queryValue('subcategory');
        if (raw === WITHOUT_SUBCATEGORY) {
            return WITHOUT_SUBCATEGORY;
        }

        const id = parseEntityId(raw);
        return id !== null && subcategoryOptions.value.some((subcategory) => subcategory.id === id) ? id : null;
    });

    const status = computed<ArticleStatusFilter>(() => {
        const raw = queryValue('status');
        return ARTICLE_STATUS_FILTERS.includes(raw as ArticleStatusFilter) ? (raw as ArticleStatusFilter) : 'all';
    });

    const name = computed(() => {
        const raw = queryValue('name');
        return raw !== null && raw.trim() !== '' ? raw : '';
    });

    const criteria = computed<AdminArticleListFilterCriteria>(() => ({
        categoryId: categoryId.value,
        subcategoryId: subcategoryId.value,
        status: status.value,
        name: name.value,
    }));

    const hasActiveFilters = computed(
        () => categoryId.value !== null || subcategoryId.value !== null || status.value !== 'all' || name.value !== '',
    );

    const filteredArticles = computed(() => {
        const nameQuery = name.value.trim().toLowerCase();

        return options.articles().filter((article) => {
            if (categoryId.value === WITHOUT_CATEGORY && article.article_category_id !== null) {
                return false;
            }
            if (typeof categoryId.value === 'number' && article.article_category_id !== categoryId.value) {
                return false;
            }
            if (subcategoryId.value === WITHOUT_SUBCATEGORY && article.article_subcategory_id !== null) {
                return false;
            }
            if (typeof subcategoryId.value === 'number' && article.article_subcategory_id !== subcategoryId.value) {
                return false;
            }
            if (status.value !== 'all' && (status.value === 'active') !== article.active) {
                return false;
            }
            if (nameQuery !== '' && !article.name.toLowerCase().includes(nameQuery)) {
                return false;
            }
            return true;
        });
    });

    /** The list's query string with a leading `?`, or `''` when no filter is set. */
    const queryString = computed(() => {
        const value = query.value.toString();
        return value === '' ? '' : `?${value}`;
    });

    function updateQuery(patch: Partial<Record<FilterKey, string | null>>) {
        const url = new URL(page.url, window.location.origin);
        for (const [key, value] of Object.entries(patch)) {
            if (value === null) {
                url.searchParams.delete(key);
            } else {
                url.searchParams.set(key, value);
            }
        }
        router.replace({ url: `${url.pathname}${url.search}`, preserveState: true, preserveScroll: true });
    }

    function setCategoryId(value: ArticleCategoryFilter) {
        if (value === categoryId.value) {
            return;
        }
        updateQuery({ category: value === null ? null : String(value), subcategory: null });
    }

    function setSubcategoryId(value: ArticleSubcategoryFilter) {
        updateQuery({ subcategory: value === null ? null : String(value) });
    }

    function setStatus(value: ArticleStatusFilter) {
        updateQuery({ status: value === 'all' ? null : value });
    }

    function setName(value: string) {
        updateQuery({ name: value.trim() === '' ? null : value });
    }

    function resetFilters() {
        updateQuery({ category: null, subcategory: null, status: null, name: null });
    }

    return {
        criteria,
        subcategoryOptions,
        filteredArticles,
        hasActiveFilters,
        queryString,
        setCategoryId,
        setSubcategoryId,
        setStatus,
        setName,
        resetFilters,
    };
}
