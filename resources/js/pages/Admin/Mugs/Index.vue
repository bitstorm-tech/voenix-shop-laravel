<script setup lang="ts">
import { shallowRef } from 'vue';
import { Link, router } from '@inertiajs/vue3';
import { Plus } from 'lucide-vue-next';
import AdminMugsTable from '@/components/admin/mugs/AdminMugsTable.vue';
import AdminArticlesFilterBar from '@/components/admin/shared/AdminArticlesFilterBar.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { useAdminArticleListFilters } from '@/composables/useAdminArticleListFilters';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { MugListItem } from '@/types/mug';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    mugs: MugListItem[];
    categories: ArticleCategory[];
    subcategories: ArticleSubcategory[];
}>();

const isReordering = shallowRef(false);

const {
    criteria,
    subcategoryOptions,
    filteredArticles: filteredMugs,
    hasActiveFilters,
    queryString,
    setCategoryId,
    setSubcategoryId,
    setStatus,
    setName,
    resetFilters,
} = useAdminArticleListFilters({
    articles: () => props.mugs,
    categories: () => props.categories,
    subcategories: () => props.subcategories,
});

// The server moves the source to the place the target holds, so the target's position is sent.
function reorderMugs(sourceId: number, targetId: number) {
    const target = props.mugs.find((mug) => mug.id === targetId);
    if (isReordering.value || !target) {
        return;
    }

    router.put(
        `/admin/mugs/${sourceId}/position`,
        { position: target.position },
        {
            preserveScroll: true,
            onStart: () => (isReordering.value = true),
            onFinish: () => (isReordering.value = false),
        },
    );
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Mugs" breakpoint="lg">
            <template #actions>
                <div class="flex flex-wrap items-center gap-2">
                    <AdminArticlesFilterBar
                        :criteria="criteria"
                        :categories="categories"
                        :subcategories="subcategoryOptions"
                        :has-active-filters="hasActiveFilters"
                        @category-id-change="setCategoryId"
                        @subcategory-id-change="setSubcategoryId"
                        @status-change="setStatus"
                        @name-change="setName"
                        @reset="resetFilters"
                    />
                    <Button as-child size="sm" data-testid="add-mug">
                        <Link :href="`/admin/mugs/create${queryString}`">
                            <Plus class="size-4" />
                            Add Mug
                        </Link>
                    </Button>
                </div>
            </template>
        </AdminPageHeader>

        <Card v-if="mugs.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No mugs found.
        </Card>

        <Card
            v-else-if="filteredMugs.length === 0"
            class="space-y-3 px-4 py-12 text-center text-sm text-muted-foreground"
            data-testid="mug-filter-empty"
        >
            <p>No mugs match the active filters.</p>
            <Button variant="outline" size="sm" @click="resetFilters">Reset filters</Button>
        </Card>

        <AdminMugsTable
            v-else
            :mugs="filteredMugs"
            :reordering="isReordering"
            :reorder-disabled="hasActiveFilters"
            :query="queryString"
            @reorder-mugs="reorderMugs"
        />
    </section>
</template>
