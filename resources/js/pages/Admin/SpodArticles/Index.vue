<script setup lang="ts">
import { shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import AdminArticlesFilterBar from '@/components/admin/shared/AdminArticlesFilterBar.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import AdminSpodArticlesTable from '@/components/admin/spod-articles/AdminSpodArticlesTable.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { useAdminArticleListFilters } from '@/composables/useAdminArticleListFilters';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { SpodArticleListItem } from '@/types/spodArticle';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    articles: SpodArticleListItem[];
    categories: ArticleCategory[];
    subcategories: ArticleSubcategory[];
}>();

const isReordering = shallowRef(false);

const {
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
} = useAdminArticleListFilters({
    articles: () => props.articles,
    categories: () => props.categories,
    subcategories: () => props.subcategories,
});

// The server moves the source to the place the target holds, so the target's position is sent.
function reorderArticles(sourceId: number, targetId: number) {
    const target = props.articles.find((article) => article.id === targetId);
    if (isReordering.value || !target) {
        return;
    }

    router.put(
        `/admin/spod-articles/${sourceId}/position`,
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
        <AdminPageHeader title="SPOD articles" breakpoint="lg">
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
                </div>
            </template>
        </AdminPageHeader>

        <Card v-if="articles.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No SPOD articles found. SPOD articles appear here after a sync run against the Spreadconnect backoffice.
        </Card>

        <Card
            v-else-if="filteredArticles.length === 0"
            class="space-y-3 px-4 py-12 text-center text-sm text-muted-foreground"
            data-testid="article-filter-empty"
        >
            <p>No SPOD articles match the active filters.</p>
            <Button variant="outline" size="sm" @click="resetFilters">Reset filters</Button>
        </Card>

        <AdminSpodArticlesTable
            v-else
            :articles="filteredArticles"
            :reordering="isReordering"
            :reorder-disabled="hasActiveFilters"
            :query="queryString"
            @reorder-articles="reorderArticles"
        />
    </section>
</template>
