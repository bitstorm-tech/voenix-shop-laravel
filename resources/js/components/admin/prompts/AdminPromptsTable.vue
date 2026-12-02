<script setup lang="ts">
import { computed } from 'vue';
import AdminPromptDropSkeleton from './AdminPromptDropSkeleton.vue';
import AdminPromptRow from './AdminPromptRow.vue';
import { Card } from '@/components/ui/card';
import { useAdminRowReorder } from '@/components/ui/reorder';
import { Table, TableBody, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import type { PromptListItem } from '@/types/prompt';

interface Props {
    prompts: readonly PromptListItem[];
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
    reorderPrompts: [sourceId: number, targetId: number];
}>();

const isReorderDisabled = computed(() => props.reordering || props.reorderDisabled);
const {
    draggedItemId: draggedPromptId,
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
    items: () => props.prompts,
    reorderDisabled: isReorderDisabled,
    dropTargetSelector: '[data-prompt-drop-id]',
    dropTargetIdAttribute: 'data-prompt-drop-id',
    onReorder: (sourceId, targetId) => {
        emit('reorderPrompts', sourceId, targetId);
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
            Saving prompt order...
        </div>

        <Table class="min-w-[62rem]">
            <TableHeader>
                <TableRow>
                    <TableHead class="w-24">Order</TableHead>
                    <TableHead class="w-14">Image</TableHead>
                    <TableHead>Title</TableHead>
                    <TableHead>Category</TableHead>
                    <TableHead>Subcategory</TableHead>
                    <TableHead>Price</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="text-right">Actions</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <template v-for="prompt in prompts" :key="prompt.id">
                    <AdminPromptDropSkeleton
                        v-if="isDropIndicator(prompt.id, 'before')"
                        :prompt-id="prompt.id"
                        @drag-over="onDragOver(prompt, $event)"
                        @drop="onDrop(prompt, $event)"
                    />
                    <AdminPromptRow
                        :prompt="prompt"
                        :dragging="draggedPromptId === prompt.id"
                        :reorder-disabled="isReorderDisabled"
                        :edit-href="`/admin/prompts/${prompt.id}/edit${query}`"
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
                    <AdminPromptDropSkeleton
                        v-if="isDropIndicator(prompt.id, 'after')"
                        :prompt-id="prompt.id"
                        @drag-over="onDragOver(prompt, $event)"
                        @drop="onDrop(prompt, $event)"
                    />
                </template>
            </TableBody>
        </Table>
    </Card>
</template>
