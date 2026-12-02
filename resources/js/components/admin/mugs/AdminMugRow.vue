<script setup lang="ts">
import { computed } from 'vue';
import { Link, router } from '@inertiajs/vue3';
import { GripVertical, Pencil } from 'lucide-vue-next';
import AdminExampleImageThumbnail from '@/components/admin/shared/AdminExampleImageThumbnail.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { TableCell, TableRow } from '@/components/ui/table';
import { formatPrice } from '@/lib/formatPrice';
import { mugVariantExampleImageUrl } from '@/lib/mugVariantExampleImage';
import { cn } from '@/lib/utils';
import type { MugListItem } from '@/types/mug';

interface Props {
    mug: MugListItem;
    editHref: string;
    dragging?: boolean;
    reorderDisabled?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
    dragging: false,
    reorderDisabled: false,
});

const emit = defineEmits<{
    dragStart: [mug: MugListItem, event: DragEvent];
    dragEnd: [];
    dragOver: [mug: MugListItem, event: DragEvent];
    drop: [mug: MugListItem, event: DragEvent];
    pointerDown: [mug: MugListItem, event: PointerEvent];
    pointerMove: [event: PointerEvent];
    pointerUp: [event: PointerEvent];
    pointerCancel: [event: PointerEvent];
    lostPointerCapture: [event: PointerEvent];
}>();

/** The default variant's picture, or the oldest variant's that has one. */
const exampleImageFilename = computed(
    () =>
        props.mug.mug_variants.find((variant) => variant.example_image_filename !== null)?.example_image_filename ??
        null,
);

const category = computed(() => {
    const name = props.mug.article_category?.name;
    if (!name) {
        return '—';
    }

    const subcategory = props.mug.article_subcategory?.name;
    return subcategory ? `${name} / ${subcategory}` : name;
});

function edit() {
    router.visit(props.editHref);
}
</script>

<template>
    <TableRow
        :data-testid="`mug-drop-${mug.id}`"
        :data-mug-drop-id="mug.id"
        :class="cn('cursor-pointer', dragging && 'opacity-50')"
        tabindex="0"
        @click="edit"
        @keydown.enter.self="edit"
        @keydown.space.self.prevent="edit"
        @dragover="emit('dragOver', mug, $event)"
        @drop="emit('drop', mug, $event)"
    >
        <TableCell class="whitespace-nowrap" @click.stop @keydown.stop>
            <Button
                type="button"
                size="icon-lg"
                variant="ghost"
                class="touch-none cursor-grab text-muted-foreground active:cursor-grabbing"
                :disabled="reorderDisabled"
                :draggable="!reorderDisabled"
                :aria-label="`Drag mug ${mug.name}`"
                :title="`Drag mug ${mug.name}`"
                @dragstart="emit('dragStart', mug, $event)"
                @dragend="emit('dragEnd')"
                @pointerdown="emit('pointerDown', mug, $event)"
                @pointermove="emit('pointerMove', $event)"
                @pointerup="emit('pointerUp', $event)"
                @pointercancel="emit('pointerCancel', $event)"
                @lostpointercapture="emit('lostPointerCapture', $event)"
            >
                <GripVertical class="size-4" />
                <span class="sr-only">Reorder mug</span>
            </Button>
        </TableCell>
        <TableCell class="whitespace-nowrap">
            <AdminExampleImageThumbnail
                :filename="exampleImageFilename"
                :title="mug.name"
                :image-url="mugVariantExampleImageUrl"
            />
        </TableCell>
        <TableCell class="min-w-40 text-foreground">{{ mug.name }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ category }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ mug.supplier?.name ?? '—' }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ mug.mug_variants.length }}</TableCell>
        <TableCell class="whitespace-nowrap" data-testid="mug-price">
            {{ mug.price ? formatPrice(mug.price.sales_total.gross) : '—' }}
        </TableCell>
        <TableCell class="whitespace-nowrap">
            <Badge :variant="mug.active ? 'success' : 'muted'">
                {{ mug.active ? 'Active' : 'Inactive' }}
            </Badge>
        </TableCell>
        <TableCell class="whitespace-nowrap text-right">
            <Button as-child variant="outline" size="icon-sm" @click.stop>
                <Link
                    :href="editHref"
                    :aria-label="`Edit mug ${mug.name}`"
                    :title="`Edit mug ${mug.name}`"
                    draggable="false"
                    @click.stop
                >
                    <Pencil class="size-4" />
                    <span class="sr-only">Edit</span>
                </Link>
            </Button>
        </TableCell>
    </TableRow>
</template>
