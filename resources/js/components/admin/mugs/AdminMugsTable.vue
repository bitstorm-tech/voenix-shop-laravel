<script setup lang="ts">
import { computed } from 'vue';
import AdminMugDropSkeleton from './AdminMugDropSkeleton.vue';
import AdminMugRow from './AdminMugRow.vue';
import { Card } from '@/components/ui/card';
import { useAdminRowReorder } from '@/components/ui/reorder';
import { Table, TableBody, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import type { MugListItem } from '@/types/mug';

interface Props {
    mugs: readonly MugListItem[];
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
    reorderMugs: [sourceId: number, targetId: number];
}>();

const isReorderDisabled = computed(() => props.reordering || props.reorderDisabled);
const {
    draggedItemId: draggedMugId,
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
    items: () => props.mugs,
    reorderDisabled: isReorderDisabled,
    dropTargetSelector: '[data-mug-drop-id]',
    dropTargetIdAttribute: 'data-mug-drop-id',
    onReorder: (sourceId, targetId) => {
        emit('reorderMugs', sourceId, targetId);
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
            Saving mug order...
        </div>

        <Table class="min-w-[48rem]">
            <TableHeader>
                <TableRow>
                    <TableHead class="w-14">Order</TableHead>
                    <TableHead class="w-14">Image</TableHead>
                    <TableHead>Name</TableHead>
                    <TableHead>Category</TableHead>
                    <TableHead>Supplier</TableHead>
                    <TableHead>Variants</TableHead>
                    <TableHead>Price</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead class="text-right">Actions</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <template v-for="mug in mugs" :key="mug.id">
                    <AdminMugDropSkeleton
                        v-if="isDropIndicator(mug.id, 'before')"
                        :mug-id="mug.id"
                        @drag-over="onDragOver(mug, $event)"
                        @drop="onDrop(mug, $event)"
                    />
                    <AdminMugRow
                        :mug="mug"
                        :dragging="draggedMugId === mug.id"
                        :reorder-disabled="isReorderDisabled"
                        :edit-href="`/admin/mugs/${mug.id}/edit${query}`"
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
                    <AdminMugDropSkeleton
                        v-if="isDropIndicator(mug.id, 'after')"
                        :mug-id="mug.id"
                        @drag-over="onDragOver(mug, $event)"
                        @drop="onDrop(mug, $event)"
                    />
                </template>
            </TableBody>
        </Table>
    </Card>
</template>
