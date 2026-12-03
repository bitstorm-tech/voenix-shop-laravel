<script setup lang="ts">
import { computed } from 'vue';
import { Link, router } from '@inertiajs/vue3';
import { GripVertical, Pencil } from 'lucide-vue-next';
import AdminExampleImageThumbnail from '@/components/admin/shared/AdminExampleImageThumbnail.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { TableCell, TableRow } from '@/components/ui/table';
import { formatAdminStamp } from '@/lib/adminStamp';
import { formatPrice } from '@/lib/formatPrice';
import { spodListingImageUrl } from '@/lib/spodImages';
import { cn } from '@/lib/utils';
import type { SpodArticleListItem } from '@/types/spodArticle';

interface Props {
    article: SpodArticleListItem;
    editHref: string;
    dragging?: boolean;
    reorderDisabled?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
    dragging: false,
    reorderDisabled: false,
});

const emit = defineEmits<{
    dragStart: [article: SpodArticleListItem, event: DragEvent];
    dragEnd: [];
    dragOver: [article: SpodArticleListItem, event: DragEvent];
    drop: [article: SpodArticleListItem, event: DragEvent];
    pointerDown: [article: SpodArticleListItem, event: PointerEvent];
    pointerMove: [event: PointerEvent];
    pointerUp: [event: PointerEvent];
    pointerCancel: [event: PointerEvent];
    lostPointerCapture: [event: PointerEvent];
}>();

const category = computed(() => {
    const name = props.article.article_category?.name;
    if (!name) {
        return '—';
    }

    const subcategory = props.article.article_subcategory?.name;
    return subcategory ? `${name} / ${subcategory}` : name;
});

function edit() {
    router.visit(props.editHref);
}
</script>

<template>
    <TableRow
        :data-testid="`spod-article-drop-${article.id}`"
        :data-spod-article-drop-id="article.id"
        :class="cn('cursor-pointer', dragging && 'opacity-50')"
        tabindex="0"
        @click="edit"
        @keydown.enter.self="edit"
        @keydown.space.self.prevent="edit"
        @dragover="emit('dragOver', article, $event)"
        @drop="emit('drop', article, $event)"
    >
        <TableCell class="whitespace-nowrap" @click.stop @keydown.stop>
            <Button
                type="button"
                size="icon-lg"
                variant="ghost"
                class="touch-none cursor-grab text-muted-foreground active:cursor-grabbing"
                :disabled="reorderDisabled"
                :draggable="!reorderDisabled"
                :aria-label="`Drag article ${article.name}`"
                :title="`Drag article ${article.name}`"
                @dragstart="emit('dragStart', article, $event)"
                @dragend="emit('dragEnd')"
                @pointerdown="emit('pointerDown', article, $event)"
                @pointermove="emit('pointerMove', $event)"
                @pointerup="emit('pointerUp', $event)"
                @pointercancel="emit('pointerCancel', $event)"
                @lostpointercapture="emit('lostPointerCapture', $event)"
            >
                <GripVertical class="size-4" />
                <span class="sr-only">Reorder article</span>
            </Button>
        </TableCell>
        <TableCell class="whitespace-nowrap">
            <AdminExampleImageThumbnail
                :filename="article.example_image_filename"
                :title="article.name"
                :image-url="spodListingImageUrl"
            />
        </TableCell>
        <TableCell class="min-w-40 text-foreground">{{ article.name }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ category }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ article.supplier.name }}</TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">{{ article.spod_variants_count }}</TableCell>
        <TableCell class="whitespace-nowrap" data-testid="spod-article-price">
            {{ article.price ? formatPrice(article.price.sales_total.gross) : '—' }}
        </TableCell>
        <TableCell class="whitespace-nowrap text-muted-foreground">
            <div data-testid="spod-article-synced-at">{{ formatAdminStamp(article.synced_at) ?? '—' }}</div>
            <Badge v-if="article.missing_since" variant="warning" data-testid="spod-article-missing">
                Missing at Spreadconnect
            </Badge>
        </TableCell>
        <TableCell class="whitespace-nowrap">
            <Badge :variant="article.active ? 'success' : 'muted'">
                {{ article.active ? 'Active' : 'Inactive' }}
            </Badge>
        </TableCell>
        <TableCell class="whitespace-nowrap text-right">
            <Button as-child variant="outline" size="icon-sm" @click.stop>
                <Link
                    :href="editHref"
                    :aria-label="`Edit article ${article.name}`"
                    :title="`Edit article ${article.name}`"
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
