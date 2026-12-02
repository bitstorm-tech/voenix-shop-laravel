<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import { Plus } from 'lucide-vue-next';
import AdminArticleCategoryDialog from '@/components/admin/articles/categories/AdminArticleCategoryDialog.vue';
import AdminArticleSubcategoryDialog from '@/components/admin/articles/categories/AdminArticleSubcategoryDialog.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import AdminCategoryGroups from '@/components/admin/shared/category-groups/AdminCategoryGroups.vue';
import type { AdminCategoryItem, AdminSubcategoryItem } from '@/components/admin/shared/category-groups/types';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    categories: ArticleCategory[];
    subcategories: ArticleSubcategory[];
}>();

const isCategoryDialogOpen = shallowRef(false);
const selectedCategory = shallowRef<ArticleCategory | null>(null);
const isSubcategoryDialogOpen = shallowRef(false);
const selectedSubcategory = shallowRef<ArticleSubcategory | null>(null);
const initialSubcategoryCategoryId = shallowRef<number | null>(null);
const isReorderingCategories = shallowRef(false);
const isReorderingSubcategoryCategoryId = shallowRef<number | null>(null);

const subcategoriesByCategoryId = computed(() =>
    props.subcategories.reduce<Record<number, ArticleSubcategory[]>>((groups, subcategory) => {
        (groups[subcategory.article_category_id] ??= []).push(subcategory);
        return groups;
    }, {}),
);

const canDeleteSelectedCategory = computed(
    () => !selectedCategory.value || !subcategoriesByCategoryId.value[selectedCategory.value.id]?.length,
);

function openCategoryDialog(category: AdminCategoryItem | null) {
    selectedCategory.value = category as ArticleCategory | null;
    isCategoryDialogOpen.value = true;
}

function openNewSubcategoryDialog(category: AdminCategoryItem) {
    initialSubcategoryCategoryId.value = category.id;
    selectedSubcategory.value = null;
    isSubcategoryDialogOpen.value = true;
}

function openSubcategoryDialog(item: AdminSubcategoryItem) {
    const subcategory = item as ArticleSubcategory;
    initialSubcategoryCategoryId.value = subcategory.article_category_id;
    selectedSubcategory.value = subcategory;
    isSubcategoryDialogOpen.value = true;
}

// The server moves the source to the place the target holds, so the target's position is sent.
function reorderCategories(sourceId: number, targetId: number) {
    const target = props.categories.find((category) => category.id === targetId);
    if (isReorderingCategories.value || !target) {
        return;
    }

    router.put(
        `/admin/article-categories/${sourceId}/position`,
        { position: target.position },
        {
            preserveScroll: true,
            onStart: () => (isReorderingCategories.value = true),
            onFinish: () => (isReorderingCategories.value = false),
        },
    );
}

function reorderSubcategories(categoryId: number, sourceId: number, targetId: number) {
    const target = props.subcategories.find((subcategory) => subcategory.id === targetId);
    if (isReorderingSubcategoryCategoryId.value !== null || !target) {
        return;
    }

    router.put(
        `/admin/article-subcategories/${sourceId}/position`,
        { position: target.position },
        {
            preserveScroll: true,
            onStart: () => (isReorderingSubcategoryCategoryId.value = categoryId),
            onFinish: () => (isReorderingSubcategoryCategoryId.value = null),
        },
    );
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Article Categories" breakpoint="lg">
            <template #actions>
                <Button type="button" size="sm" @click="openCategoryDialog(null)">
                    <Plus class="size-4" />
                    New Category
                </Button>
            </template>
        </AdminPageHeader>

        <Card v-if="categories.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No article categories found.
        </Card>

        <AdminCategoryGroups
            v-else
            :categories="categories"
            :subcategories-by-category-id="subcategoriesByCategoryId"
            :reordering="isReorderingCategories"
            :reordering-subcategory-category-id="isReorderingSubcategoryCategoryId"
            category-label="article category"
            subcategory-label="article subcategory"
            subcategory-count-label="article subcategory"
            subcategory-plural-label="article subcategories"
            add-subcategory-label="New Subcategory"
            empty-subcategories-label="No subcategories yet."
            test-id-prefix="article"
            @edit-category="openCategoryDialog"
            @delete-category="openCategoryDialog"
            @add-subcategory="openNewSubcategoryDialog"
            @edit-subcategory="openSubcategoryDialog"
            @delete-subcategory="openSubcategoryDialog"
            @reorder-categories="reorderCategories"
            @reorder-subcategories="reorderSubcategories"
        />

        <AdminArticleCategoryDialog
            v-model:open="isCategoryDialogOpen"
            :category="selectedCategory"
            :can-delete="canDeleteSelectedCategory"
            :delete-disabled-reason="canDeleteSelectedCategory ? null : 'Remove subcategories first.'"
        />

        <AdminArticleSubcategoryDialog
            v-model:open="isSubcategoryDialogOpen"
            :subcategory="selectedSubcategory"
            :categories="categories"
            :initial-category-id="initialSubcategoryCategoryId"
        />
    </section>
</template>
