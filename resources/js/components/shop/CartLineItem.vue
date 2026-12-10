<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { Minus, Package, Plus, Trash2 } from 'lucide-vue-next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { formatPrice } from '@/lib/formatPrice';
import { appearanceOf, isSpodArticle, variantPhotoUrl } from '@/lib/catalog';
import type { CartLine, ShopArticle, SpodVariant } from '@/types/shop';
import { printImageUrl as printImageUrlOf } from '@/lib/images';

const props = withDefaults(
    defineProps<{
        item: CartLine;
        /** The catalog entry of the line; absent when the article is no longer on sale. */
        article?: ShopArticle;
        busy?: boolean;
    }>(),
    {
        article: undefined,
        busy: false,
    },
);

const emit = defineEmits<{
    updateQuantity: [quantity: number];
    remove: [];
}>();

const { t } = useI18n();

const articleName = computed(() => props.item.article_name);
const printImageUrl = computed(() => printImageUrlOf(props.item.image_id, 400));
const catalogArticle = computed(() => props.article);

const catalogVariant = computed(() =>
    (catalogArticle.value?.variants as { id: number }[] | undefined)?.find(
        (candidate) => candidate.id === props.item.variant_id,
    ),
);
/** The colour of a SPOD line, whose hex tints the fallback icon. */
const spodAppearance = computed(() => {
    const article = catalogArticle.value;
    const variant = catalogVariant.value;
    return article && variant && isSpodArticle(article) ? appearanceOf(article, variant as SpodVariant) : null;
});

/** The catalog photo of the ordered variant: a mug variant's own, or the first of its colour's. */
const variantImageUrl = computed(() => {
    const article = catalogArticle.value;
    const variant = catalogVariant.value;
    return article && variant ? variantPhotoUrl(article, variant as SpodVariant) : null;
});
const colorStyle = computed(() => ({
    backgroundColor: props.item.outside_color_code ?? 'transparent',
    boxShadow: props.item.inside_color_code ? `inset 0 -16px 24px -8px ${props.item.inside_color_code}` : undefined,
}));
/**
 * Which shape the line falls back to while no variant photo is there. A mug is a circle of its two
 * colour codes, which a mug line carries itself; a SPOD line has no colour codes at all - its colour
 * is part of the composed variant name ("Black / M") and its hex only exists in the catalog, so the
 * package icon is tinted from there and stays a grey outline when the catalog cannot answer.
 */
const isSpodLine = computed(() => props.item.article_type === 'SPOD');
const lineTotal = computed(() => formatPrice((props.item.price + props.item.prompt_price) * props.item.quantity));
</script>

<template>
    <Card
        as="li"
        class="flex flex-col overflow-hidden shadow-sm transition-shadow hover:shadow-md sm:flex-row"
        data-testid="cart-line-item"
    >
        <!-- Product photo and print motif side by side; on phones the pair tops the card -->
        <div class="flex shrink-0 divide-x divide-border/60">
            <div class="aspect-square w-1/2 shrink-0 bg-muted/50 sm:aspect-auto sm:h-auto sm:w-32">
                <img
                    v-if="variantImageUrl"
                    :src="variantImageUrl"
                    :alt="articleName"
                    data-testid="cart-line-variant-image"
                    class="size-full object-cover"
                />
                <div v-else class="flex size-full items-center justify-center">
                    <Package
                        v-if="isSpodLine"
                        class="size-16 text-muted-foreground"
                        data-testid="cart-line-spod-fallback"
                        :fill="spodAppearance?.color_hex ?? 'none'"
                    />
                    <div
                        v-else
                        class="size-16 rounded-full shadow-inner"
                        data-testid="cart-line-mug-fallback"
                        :style="colorStyle"
                    />
                </div>
            </div>
            <div class="aspect-square w-1/2 shrink-0 bg-muted/50 sm:aspect-auto sm:w-32">
                <img :src="printImageUrl" :alt="t('cart.preview.printAlt')" class="size-full object-cover" />
            </div>
        </div>

        <!-- Item details -->
        <div class="flex min-w-0 flex-1 flex-col p-4 sm:p-5">
            <div class="flex items-start justify-between gap-3">
                <div class="min-w-0">
                    <h3 class="font-semibold sm:text-lg">{{ articleName }}</h3>
                    <p class="mt-0.5 text-sm text-muted-foreground">
                        {{ item.variant_name }}
                    </p>
                    <div class="mt-2 flex flex-wrap items-center gap-2">
                        <Badge
                            v-if="item.prompt_id !== null"
                            class="rounded-full border-none bg-primary/10 normal-case tracking-normal text-primary"
                        >
                            {{ t('cart.aiDesign') }}
                        </Badge>
                        <Badge
                            v-if="!item.available"
                            class="border border-destructive/30 bg-destructive/10 normal-case tracking-normal text-destructive"
                            data-testid="cart-line-unavailable"
                        >
                            {{ t('cart.unavailable') }}
                        </Badge>
                    </div>
                </div>
                <Button
                    variant="ghost"
                    size="icon-sm"
                    class="text-muted-foreground hover:text-destructive"
                    :disabled="busy"
                    :aria-label="t('cart.removeItem', { item: articleName })"
                    @click="emit('remove')"
                >
                    <Trash2 class="size-4" />
                </Button>
            </div>

            <div class="mt-auto flex items-center justify-between gap-3 pt-4">
                <!-- Quantity controls -->
                <div class="flex items-center gap-1 rounded-lg bg-muted/60 p-1">
                    <Button
                        variant="ghost"
                        size="icon-sm"
                        class="size-7 rounded-md bg-background shadow-sm"
                        :disabled="busy || item.quantity <= 1 || !item.available"
                        :aria-label="t('cart.decreaseQuantity', { item: articleName })"
                        @click="emit('updateQuantity', item.quantity - 1)"
                    >
                        <Minus class="size-3.5" />
                    </Button>
                    <span class="w-8 text-center text-sm font-semibold tabular-nums">
                        {{ item.quantity }}
                    </span>
                    <Button
                        variant="ghost"
                        size="icon-sm"
                        class="size-7 rounded-md bg-background shadow-sm"
                        :disabled="busy || item.quantity >= 99 || !item.available"
                        :aria-label="t('cart.increaseQuantity', { item: articleName })"
                        @click="emit('updateQuantity', item.quantity + 1)"
                    >
                        <Plus class="size-3.5" />
                    </Button>
                </div>

                <span class="text-base font-bold tabular-nums sm:text-lg">{{ lineTotal }}</span>
            </div>
        </div>
    </Card>
</template>
