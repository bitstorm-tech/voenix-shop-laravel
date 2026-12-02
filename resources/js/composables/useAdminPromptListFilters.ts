import { computed } from 'vue';
import { router, usePage } from '@inertiajs/vue3';
import type { PromptListItem } from '@/types/prompt';
import type { PromptCategory, PromptSubcategory } from '@/types/promptCategory';

export const WITHOUT_SUBCATEGORY = 'none';

export const PROMPT_STATUS_FILTERS = ['all', 'active', 'inactive', 'archived'] as const;
export type PromptStatusFilter = (typeof PROMPT_STATUS_FILTERS)[number];
export type PromptStatus = Exclude<PromptStatusFilter, 'all'>;
export type PromptSubcategoryFilter = number | typeof WITHOUT_SUBCATEGORY | null;

type FilterKey = 'category' | 'subcategory' | 'status' | 'title';

export interface AdminPromptListFilterCriteria {
    categoryId: number | null;
    subcategoryId: PromptSubcategoryFilter;
    status: PromptStatusFilter;
    title: string;
}

export interface UseAdminPromptListFiltersOptions {
    prompts: () => readonly PromptListItem[];
    categories: () => readonly PromptCategory[];
    subcategories: () => readonly PromptSubcategory[];
}

export function derivePromptStatus(prompt: Pick<PromptListItem, 'active' | 'archived'>): PromptStatus {
    if (prompt.archived) {
        return 'archived';
    }
    return prompt.active ? 'active' : 'inactive';
}

function parseEntityId(value: string | null): number | null {
    if (value === null || !/^\d+$/.test(value)) {
        return null;
    }

    const id = Number(value);
    return Number.isSafeInteger(id) && id > 0 ? id : null;
}

/** The filters live in the page URL, so a reload or a shared link shows the same selection. */
export function useAdminPromptListFilters(options: UseAdminPromptListFiltersOptions) {
    const page = usePage();
    const query = computed(() => new URL(page.url, window.location.origin).searchParams);

    function queryValue(key: FilterKey): string | null {
        const value = query.value.get(key);
        return value === null || value === '' ? null : value;
    }

    const categoryId = computed(() => {
        const id = parseEntityId(queryValue('category'));
        return id !== null && options.categories().some((category) => category.id === id) ? id : null;
    });

    const subcategoryOptions = computed(() => {
        if (categoryId.value === null) {
            return [];
        }

        return options.subcategories().filter((subcategory) => subcategory.prompt_category_id === categoryId.value);
    });

    const subcategoryId = computed<PromptSubcategoryFilter>(() => {
        if (categoryId.value === null) {
            return null;
        }

        const raw = queryValue('subcategory');
        if (raw === WITHOUT_SUBCATEGORY) {
            return WITHOUT_SUBCATEGORY;
        }

        const id = parseEntityId(raw);
        return id !== null && subcategoryOptions.value.some((subcategory) => subcategory.id === id) ? id : null;
    });

    const status = computed<PromptStatusFilter>(() => {
        const raw = queryValue('status');
        return PROMPT_STATUS_FILTERS.includes(raw as PromptStatusFilter) ? (raw as PromptStatusFilter) : 'all';
    });

    const title = computed(() => {
        const raw = queryValue('title');
        return raw !== null && raw.trim() !== '' ? raw : '';
    });

    const criteria = computed<AdminPromptListFilterCriteria>(() => ({
        categoryId: categoryId.value,
        subcategoryId: subcategoryId.value,
        status: status.value,
        title: title.value,
    }));

    const hasActiveFilters = computed(
        () => categoryId.value !== null || subcategoryId.value !== null || status.value !== 'all' || title.value !== '',
    );

    const filteredPrompts = computed(() => {
        const titleQuery = title.value.trim().toLowerCase();

        return options.prompts().filter((prompt) => {
            if (categoryId.value !== null && prompt.prompt_category_id !== categoryId.value) {
                return false;
            }
            if (subcategoryId.value === WITHOUT_SUBCATEGORY && prompt.prompt_subcategory_id !== null) {
                return false;
            }
            if (typeof subcategoryId.value === 'number' && prompt.prompt_subcategory_id !== subcategoryId.value) {
                return false;
            }
            if (status.value !== 'all' && derivePromptStatus(prompt) !== status.value) {
                return false;
            }
            if (titleQuery !== '' && !prompt.title.toLowerCase().includes(titleQuery)) {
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

    function setCategoryId(value: number | null) {
        if (value === categoryId.value) {
            return;
        }
        updateQuery({ category: value === null ? null : String(value), subcategory: null });
    }

    function setSubcategoryId(value: PromptSubcategoryFilter) {
        updateQuery({
            subcategory: value === null ? null : value === WITHOUT_SUBCATEGORY ? WITHOUT_SUBCATEGORY : String(value),
        });
    }

    function setStatus(value: PromptStatusFilter) {
        updateQuery({ status: value === 'all' ? null : value });
    }

    function setTitle(value: string) {
        updateQuery({ title: value.trim() === '' ? null : value });
    }

    function resetFilters() {
        updateQuery({ category: null, subcategory: null, status: null, title: null });
    }

    return {
        criteria,
        subcategoryOptions,
        filteredPrompts,
        hasActiveFilters,
        queryString,
        setCategoryId,
        setSubcategoryId,
        setStatus,
        setTitle,
        resetFilters,
    };
}
