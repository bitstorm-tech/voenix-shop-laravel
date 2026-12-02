<script setup lang="ts">
import { shallowRef } from 'vue';
import { Link, router } from '@inertiajs/vue3';
import { Plus } from 'lucide-vue-next';
import AdminPromptsFilterBar from '@/components/admin/prompts/AdminPromptsFilterBar.vue';
import AdminPromptsTable from '@/components/admin/prompts/AdminPromptsTable.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { useAdminPromptListFilters } from '@/composables/useAdminPromptListFilters';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { PromptListItem } from '@/types/prompt';
import type { PromptCategory, PromptSubcategory } from '@/types/promptCategory';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    prompts: PromptListItem[];
    categories: PromptCategory[];
    subcategories: PromptSubcategory[];
}>();

const isReordering = shallowRef(false);

const {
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
} = useAdminPromptListFilters({
    prompts: () => props.prompts,
    categories: () => props.categories,
    subcategories: () => props.subcategories,
});

// The server moves the source to the place the target holds, so the target's position is sent.
function reorderPrompts(sourceId: number, targetId: number) {
    const target = props.prompts.find((prompt) => prompt.id === targetId);
    if (isReordering.value || !target) {
        return;
    }

    router.put(
        `/admin/prompts/${sourceId}/position`,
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
        <AdminPageHeader title="All Prompts" breakpoint="lg">
            <template #actions>
                <div class="flex flex-wrap items-center gap-2">
                    <AdminPromptsFilterBar
                        :criteria="criteria"
                        :categories="categories"
                        :subcategories="subcategoryOptions"
                        :has-active-filters="hasActiveFilters"
                        @category-id-change="setCategoryId"
                        @subcategory-id-change="setSubcategoryId"
                        @status-change="setStatus"
                        @title-change="setTitle"
                        @reset="resetFilters"
                    />
                    <Button as-child size="sm">
                        <Link :href="`/admin/prompts/create${queryString}`">
                            <Plus class="size-4" />
                            New Prompt
                        </Link>
                    </Button>
                </div>
            </template>
        </AdminPageHeader>

        <Card v-if="prompts.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No prompts found.
        </Card>

        <Card
            v-else-if="filteredPrompts.length === 0"
            class="space-y-3 px-4 py-12 text-center text-sm text-muted-foreground"
            data-testid="prompt-filter-empty"
        >
            <p>No Prompts match the active filters.</p>
            <Button variant="outline" size="sm" @click="resetFilters">Reset filters</Button>
        </Card>

        <AdminPromptsTable
            v-else
            :prompts="filteredPrompts"
            :reordering="isReordering"
            :reorder-disabled="hasActiveFilters"
            :query="queryString"
            @reorder-prompts="reorderPrompts"
        />
    </section>
</template>
