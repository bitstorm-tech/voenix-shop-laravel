<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { GripVertical, Pencil } from 'lucide-vue-next';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { TableCell, TableRow } from '@/components/ui/table';
import AdminExampleImageThumbnail from '@/components/admin/shared/AdminExampleImageThumbnail.vue';
import { derivePromptStatus } from '@/composables/useAdminPromptListFilters';
import { formatPrice } from '@/lib/formatPrice';
import { promptExampleImageUrl } from '@/lib/promptExampleImage';
import { cn } from '@/lib/utils';
import type { PromptListItem } from '@/types/prompt';

interface Props {
    prompt: PromptListItem;
    editHref: string;
    dragging?: boolean;
    reorderDisabled?: boolean;
}

withDefaults(defineProps<Props>(), {
    dragging: false,
    reorderDisabled: false,
});

const emit = defineEmits<{
    dragStart: [prompt: PromptListItem, event: DragEvent];
    dragEnd: [];
    dragOver: [prompt: PromptListItem, event: DragEvent];
    drop: [prompt: PromptListItem, event: DragEvent];
    pointerDown: [prompt: PromptListItem, event: PointerEvent];
    pointerMove: [event: PointerEvent];
    pointerUp: [event: PointerEvent];
    pointerCancel: [event: PointerEvent];
    lostPointerCapture: [event: PointerEvent];
}>();

function getPromptStatus(prompt: PromptListItem): {
    label: string;
    variant: BadgeVariants['variant'];
} {
    switch (derivePromptStatus(prompt)) {
        case 'archived':
            return { label: 'Archived', variant: 'muted' };
        case 'active':
            return { label: 'Active', variant: 'success' };
        case 'inactive':
            return { label: 'Inactive', variant: 'warning' };
    }
}
</script>

<template>
    <TableRow
        :data-testid="`prompt-drop-${prompt.id}`"
        :data-prompt-drop-id="prompt.id"
        :class="cn(dragging && 'opacity-50')"
        @dragover="emit('dragOver', prompt, $event)"
        @drop="emit('drop', prompt, $event)"
    >
        <TableCell class="whitespace-nowrap">
            <div class="flex items-center gap-1">
                <Button
                    type="button"
                    size="icon-lg"
                    variant="ghost"
                    class="touch-none cursor-grab text-muted-foreground active:cursor-grabbing"
                    :disabled="reorderDisabled"
                    :draggable="!reorderDisabled"
                    :aria-label="`Drag prompt ${prompt.title}`"
                    :title="`Drag prompt ${prompt.title}`"
                    @dragstart="emit('dragStart', prompt, $event)"
                    @dragend="emit('dragEnd')"
                    @pointerdown="emit('pointerDown', prompt, $event)"
                    @pointermove="emit('pointerMove', $event)"
                    @pointerup="emit('pointerUp', $event)"
                    @pointercancel="emit('pointerCancel', $event)"
                    @lostpointercapture="emit('lostPointerCapture', $event)"
                >
                    <GripVertical class="size-4" />
                    <span class="sr-only">Reorder prompt</span>
                </Button>
                <span class="min-w-6 text-right text-sm tabular-nums text-muted-foreground">
                    {{ prompt.position }}
                </span>
            </div>
        </TableCell>
        <TableCell class="whitespace-nowrap">
            <AdminExampleImageThumbnail
                :filename="prompt.example_image_filename"
                :title="prompt.title"
                :image-url="promptExampleImageUrl"
            />
        </TableCell>
        <TableCell class="min-w-60 text-foreground">{{ prompt.title }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ prompt.prompt_category.name }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">
            {{ prompt.prompt_subcategory?.name ?? '—' }}
        </TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">
            {{ prompt.price ? formatPrice(prompt.price.sales_total.gross) : '—' }}
        </TableCell>
        <TableCell class="whitespace-nowrap">
            <Badge :variant="getPromptStatus(prompt).variant">{{ getPromptStatus(prompt).label }}</Badge>
        </TableCell>
        <TableCell class="whitespace-nowrap text-right">
            <Button
                as-child
                variant="outline"
                size="icon-sm"
                :aria-label="`Edit prompt ${prompt.title}`"
                :title="`Edit prompt ${prompt.title}`"
            >
                <Link :href="editHref">
                    <Pencil class="size-4" />
                    <span class="sr-only">Edit</span>
                </Link>
            </Button>
        </TableCell>
    </TableRow>
</template>
