import { computed } from 'vue';
import { router, usePage } from '@inertiajs/vue3';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { MugListItem } from '@/types/mug';

export const WITHOUT_CATEGORY = 'none';
export const WITHOUT_SUBCATEGORY = 'none';

export const MUG_STATUS_FILTERS = ['all', 'active', 'inactive'] as const;
export type MugStatusFilter = (typeof MUG_STATUS_FILTERS)[number];
export type MugCategoryFilter = number | typeof WITHOUT_CATEGORY | null;
export type MugSubcategoryFilter = number | typeof WITHOUT_SUBCATEGORY | null;

type FilterKey = 'category' | 'subcategory' | 'status' | 'name';

export interface AdminMugListFilterCriteria {
    categoryId: MugCategoryFilter;
    subcategoryId: MugSubcategoryFilter;
    status: MugStatusFilter;
    name: string;
}

export interface UseAdminMugListFiltersOptions {
    mugs: () => readonly MugListItem[];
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
export function useAdminMugListFilters(options: UseAdminMugListFiltersOptions) {
    const page = usePage();
    const query = computed(() => new URL(page.url, window.location.origin).searchParams);

    function queryValue(key: FilterKey): string | null {
        const value = query.value.get(key);
        return value === null || value === '' ? null : value;
    }

    const categoryId = computed<MugCategoryFilter>(() => {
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

    const subcategoryId = computed<MugSubcategoryFilter>(() => {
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

    const status = computed<MugStatusFilter>(() => {
        const raw = queryValue('status');
        return MUG_STATUS_FILTERS.includes(raw as MugStatusFilter) ? (raw as MugStatusFilter) : 'all';
    });

    const name = computed(() => {
        const raw = queryValue('name');
        return raw !== null && raw.trim() !== '' ? raw : '';
    });

    const criteria = computed<AdminMugListFilterCriteria>(() => ({
        categoryId: categoryId.value,
        subcategoryId: subcategoryId.value,
        status: status.value,
        name: name.value,
    }));

    const hasActiveFilters = computed(
        () => categoryId.value !== null || subcategoryId.value !== null || status.value !== 'all' || name.value !== '',
    );

    const filteredMugs = computed(() => {
        const nameQuery = name.value.trim().toLowerCase();

        return options.mugs().filter((mug) => {
            if (categoryId.value === WITHOUT_CATEGORY && mug.article_category_id !== null) {
                return false;
            }
            if (typeof categoryId.value === 'number' && mug.article_category_id !== categoryId.value) {
                return false;
            }
            if (subcategoryId.value === WITHOUT_SUBCATEGORY && mug.article_subcategory_id !== null) {
                return false;
            }
            if (typeof subcategoryId.value === 'number' && mug.article_subcategory_id !== subcategoryId.value) {
                return false;
            }
            if (status.value !== 'all' && (status.value === 'active') !== mug.active) {
                return false;
            }
            if (nameQuery !== '' && !mug.name.toLowerCase().includes(nameQuery)) {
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

    function setCategoryId(value: MugCategoryFilter) {
        if (value === categoryId.value) {
            return;
        }
        updateQuery({ category: value === null ? null : String(value), subcategory: null });
    }

    function setSubcategoryId(value: MugSubcategoryFilter) {
        updateQuery({ subcategory: value === null ? null : String(value) });
    }

    function setStatus(value: MugStatusFilter) {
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
        filteredMugs,
        hasActiveFilters,
        queryString,
        setCategoryId,
        setSubcategoryId,
        setStatus,
        setName,
        resetFilters,
    };
}
