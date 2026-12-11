<script setup lang="ts">
import { computed } from 'vue';
import AdminSpodArticleDropSkeleton from './AdminSpodArticleDropSkeleton.vue';
import AdminSpodArticleRow from './AdminSpodArticleRow.vue';
import { Card } from '@/components/ui/card';
import { useAdminRowReorder } from '@/components/ui/reorder';
import { Table, TableBody, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import type { SpodArticleListItem } from '@/types/spodArticle';

interface Props {
    articles: readonly SpodArticleListItem[];
    reordering?: boolean;
    reorderDisabled?: boolean;
    /** The list's query string, so the editor can lead back to the same filters. */
    query?: string;
}

const props = withDefaults(defineProps<Props>(), {
    reordering: false,
    reorderDisabled: false,
    query: '',
});

const emit = defineEmits<{
    reorderArticles: [sourceId: number, targetId: number];
}>();

const isReorderDisabled = computed(() => props.reordering || props.reorderDisabled);
const {
    draggedItemId: draggedArticleId,
    clearVisualDragState,
    isDropIndicator,
    onDragOver,
    onDragStart,
    onDrop,
    onLostPointerCapture,
    onPointerCancel,
    onPointerDown,
    onPointerMove,
    onPointerUp,
} = useAdminRowReorder({
    items: () => props.articles,
    reorderDisabled: isReorderDisabled,
    dropTargetSelector: '[data-spod-article-drop-id]',
    dropTargetIdAttribute: 'data-spod-article-drop-id',
    onReorder: (sourceId, targetId) => {
        emit('reorderArticles', sourceId, targetId);
    },
});
</script>

<template>
    <Card class="overflow-hidden" :aria-busy="isReorderDisabled">
        <div
            v-if="reordering"
            class="border-b border-border bg-muted/20 px-4 py-2 text-sm text-muted-foreground"
            role="status"
        >
            Saving article order...
        </div>

        <Table class="min-w-[54rem]">
            <TableHeader>
                <TableRow>
                    <TableHead class="w-14">Order</TableHead>
                    <TableHead class="w-14">Image</TableHead>
                    <TableHead>Name</TableHead>
                    <TableHead>Category</TableHead>
                    <TableHead>Supplier</TableHead>
                    <TableHead>Variants</TableHead>
                    <TableHead>Price</TableHead>
                    <TableHead>Synced</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="text-right">Actions</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <template v-for="article in articles" :key="article.id">
                    <AdminSpodArticleDropSkeleton
                        v-if="isDropIndicator(article.id, 'before')"
                        :article-id="article.id"
                        @drag-over="onDragOver(article, $event)"
                        @drop="onDrop(article, $event)"
                    />
                    <AdminSpodArticleRow
                        :article="article"
                        :dragging="draggedArticleId === article.id"
                        :reorder-disabled="isReorderDisabled"
                        :edit-href="`/admin/spod-articles/${article.id}/edit${query}`"
                        @drag-start="onDragStart"
                        @drag-end="clearVisualDragState"
                        @drag-over="onDragOver"
                        @drop="onDrop"
                        @pointer-down="onPointerDown"
                        @pointer-move="onPointerMove"
                        @pointer-up="onPointerUp"
                        @pointer-cancel="onPointerCancel"
                        @lost-pointer-capture="onLostPointerCapture"
                    />
                    <AdminSpodArticleDropSkeleton
                        v-if="isDropIndicator(article.id, 'after')"
                        :article-id="article.id"
                        @drag-over="onDragOver(article, $event)"
                        @drop="onDrop(article, $event)"
                    />
                </template>
            </TableBody>
        </Table>
    </Card>
</template>
