<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { ChevronDown } from 'lucide-vue-next';
import AdminExampleImageThumbnail from '@/components/admin/shared/AdminExampleImageThumbnail.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { sizeRank, spodListingImageUrl } from '@/lib/spodImages';
import { cn } from '@/lib/utils';
import type { SpodAppearance, SpodVariant } from '@/types/spodArticle';

/**
 * The synced variants of one SPOD article, read-only, one row per colour (appearance).
 *
 * Grouped by colour, an article is a handful of rows, each showing its sizes as chips: a
 * struck-through chip is a size the partner no longer offers, the highlighted one is the default
 * variant. The partner's identifiers are what an operator needs to find the same row again in the
 * Spreadconnect backoffice, and nothing else, so they sit behind one toggle.
 */
const props = defineProps<{
    variants: readonly SpodVariant[];
    appearances: readonly SpodAppearance[];
}>();

const showTechnicalIds = shallowRef(false);

/** One group per appearance that has variants, in the appearances' order. */
const groups = computed(() =>
    props.appearances.flatMap((appearance) => {
        const variants = props.variants
            .filter((variant) => variant.spod_appearance_id === appearance.id)
            .sort((a, b) => sizeRank(a.size_label) - sizeRank(b.size_label));
        if (variants.length === 0) {
            return [];
        }

        return [
            {
                appearance,
                listingImages: appearance.spod_images.filter((image) => image.role === 'LISTING'),
                variants,
                activeCount: variants.filter((variant) => variant.active).length,
            },
        ];
    }),
);

function sizeChipTitle(appearance: SpodAppearance, variant: SpodVariant) {
    const parts = [`${appearance.color_name} / ${variant.size_label}`];
    if (variant.is_default) {
        parts.push('default variant');
    }
    if (!variant.active) {
        parts.push('inactive');
    }
    return parts.join(' — ');
}
</script>

<template>
    <div class="space-y-3">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="text-xs text-muted-foreground">
                A struck-through size is one the partner no longer offers. The highlighted size is the default variant.
            </p>
            <Button
                type="button"
                variant="outline"
                size="sm"
                :aria-expanded="showTechnicalIds"
                data-testid="technical-ids"
                @click="showTechnicalIds = !showTechnicalIds"
            >
                <ChevronDown :class="cn('size-4 transition-transform', showTechnicalIds && 'rotate-180')" />
                {{ showTechnicalIds ? 'Hide' : 'Show' }} technical IDs
            </Button>
        </div>

        <ul class="divide-y divide-border rounded-lg border border-border bg-background">
            <li
                v-for="group in groups"
                :key="group.appearance.id"
                :class="cn('space-y-3 p-3', group.activeCount === 0 && 'bg-muted/20')"
                :data-testid="`spod-colour-${group.appearance.color_name}`"
            >
                <div class="flex flex-wrap items-center gap-3">
                    <div class="flex shrink-0 items-center gap-1.5">
                        <AdminExampleImageThumbnail
                            v-for="image in group.listingImages"
                            :key="image.id"
                            :filename="image.filename"
                            :title="group.appearance.color_name"
                            :image-url="spodListingImageUrl"
                        />
                        <AdminExampleImageThumbnail
                            v-if="group.listingImages.length === 0"
                            :title="group.appearance.color_name"
                            :image-url="spodListingImageUrl"
                        />
                    </div>
                    <span class="flex w-44 shrink-0 items-center gap-2 font-medium text-foreground">
                        <span
                            class="size-4 shrink-0 rounded-full border border-border"
                            :style="{ backgroundColor: group.appearance.color_hex }"
                            :title="group.appearance.color_hex"
                        />
                        {{ group.appearance.color_name }}
                    </span>

                    <ul class="flex flex-wrap items-center gap-1.5" aria-label="Sizes">
                        <li v-for="variant in group.variants" :key="variant.id">
                            <span
                                :class="
                                    cn(
                                        'inline-flex min-w-9 justify-center rounded-md border px-2 py-0.5 text-xs',
                                        variant.active
                                            ? 'border-border text-foreground'
                                            : 'border-dashed border-border text-muted-foreground line-through',
                                        variant.is_default && 'border-primary bg-primary/10 font-semibold text-primary',
                                    )
                                "
                                :title="sizeChipTitle(group.appearance, variant)"
                                :data-testid="`spod-size-${variant.id}`"
                            >
                                {{ variant.size_label }}
                            </span>
                        </li>
                    </ul>

                    <span class="ml-auto text-xs text-muted-foreground">
                        <Badge v-if="group.activeCount === 0" variant="muted">Inactive</Badge>
                        <template v-else>{{ group.activeCount }} of {{ group.variants.length }} active</template>
                    </span>
                </div>

                <Table v-if="showTechnicalIds" class="min-w-[40rem]">
                    <TableHeader>
                        <TableRow>
                            <TableHead class="w-16">Size</TableHead>
                            <TableHead>Variant ID</TableHead>
                            <TableHead>SKU</TableHead>
                            <TableHead>Product / appearance / size ID</TableHead>
                            <TableHead>Status</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow
                            v-for="variant in group.variants"
                            :key="variant.id"
                            :data-testid="`spod-variant-${variant.id}`"
                        >
                            <TableCell class="whitespace-nowrap">{{ variant.size_label }}</TableCell>
                            <TableCell class="whitespace-nowrap text-muted-foreground">
                                {{ variant.spreadconnect_variant_id }}
                            </TableCell>
                            <TableCell class="whitespace-nowrap text-muted-foreground">
                                {{ variant.sku ?? '—' }}
                            </TableCell>
                            <TableCell class="whitespace-nowrap text-muted-foreground">
                                {{ variant.product_type_id }} / {{ group.appearance.spreadconnect_appearance_id }} /
                                {{ variant.size_id }}
                            </TableCell>
                            <TableCell class="whitespace-nowrap">
                                <Badge :variant="variant.active ? 'success' : 'muted'">
                                    {{ variant.active ? 'Active' : 'Inactive' }}
                                </Badge>
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>
            </li>
        </ul>
    </div>
</template>
