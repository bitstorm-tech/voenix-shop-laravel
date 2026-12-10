<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { computed, reactive, shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { ShoppingBag, ArrowRight, Trash2 } from 'lucide-vue-next';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import CartLineItem from '@/components/shop/CartLineItem.vue';
import CartSummary from '@/components/shop/CartSummary.vue';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { findArticle } from '@/lib/catalog';
import type { CartLine, CartView, ShopArticle } from '@/types/shop';

defineOptions({ layout: ShopLayout });

const props = defineProps<{
    cart: CartView;
    articles: ShopArticle[];
}>();

const { t } = useI18n();

const busyItemIds = reactive(new Set<number>());
const mutationFailed = shallowRef(false);
const isClearing = shallowRef(false);
const isMutating = computed(() => isClearing.value || busyItemIds.size > 0);
const hasUnavailableItem = computed(() => props.cart.items.some((item) => !item.available));

function articleOf(item: CartLine): ShopArticle | undefined {
    return findArticle(props.articles, item.article_type, item.article_id);
}

const lineVisit = (id: number) => ({
    preserveScroll: true,
    onStart: () => {
        mutationFailed.value = false;
        busyItemIds.add(id);
    },
    // A refused change (the line can no longer be bought) must not stay invisible.
    onError: () => (mutationFailed.value = true),
    onFinish: () => busyItemIds.delete(id),
});

function updateQuantity(id: number, quantity: number) {
    router.patch(`/cart/items/${id}`, { quantity }, lineVisit(id));
}

function removeItem(id: number) {
    router.delete(`/cart/items/${id}`, lineVisit(id));
}

function clearCart() {
    router.delete('/cart', {
        preserveScroll: true,
        onStart: () => {
            mutationFailed.value = false;
            isClearing.value = true;
        },
        onError: () => (mutationFailed.value = true),
        onFinish: () => (isClearing.value = false),
    });
}

function reloadCart() {
    mutationFailed.value = false;
    router.reload();
}
</script>

<template>
    <div class="space-y-6 pb-12">
        <template v-if="cart.items.length > 0">
            <div class="flex items-end justify-between gap-4">
                <div>
                    <h1 class="font-heading text-2xl font-bold tracking-tight sm:text-3xl">
                        {{ t('cart.title') }}
                    </h1>
                    <p class="mt-1 text-sm text-muted-foreground">
                        {{ t('cart.itemCount', cart.total_items) }}
                    </p>
                </div>
                <Button variant="destructive" size="sm" :disabled="isMutating" @click="clearCart">
                    <Trash2 class="size-4" />
                    <span class="hidden sm:inline">{{ t('cart.clearCart') }}</span>
                </Button>
            </div>

            <Alert v-if="mutationFailed" variant="destructive" data-testid="cart-mutation-error">
                <p class="m-0 text-sm">{{ t('cart.mutationFailed') }}</p>
                <Button class="mt-3" variant="outline" size="sm" @click="reloadCart">
                    {{ t('cart.reload') }}
                </Button>
            </Alert>

            <Alert v-if="hasUnavailableItem" variant="destructive" data-testid="cart-unavailable-hint">
                <p class="m-0 text-sm">{{ t('cart.unavailableHint') }}</p>
            </Alert>

            <div class="grid grid-cols-1 gap-8 lg:grid-cols-3">
                <div class="lg:col-span-2">
                    <ul class="space-y-4">
                        <CartLineItem
                            v-for="item in cart.items"
                            :key="item.id"
                            :item="item"
                            :article="articleOf(item)"
                            :busy="busyItemIds.has(item.id)"
                            @update-quantity="updateQuantity(item.id, $event)"
                            @remove="removeItem(item.id)"
                        />
                    </ul>
                </div>

                <div class="lg:col-span-1">
                    <CartSummary
                        class="lg:sticky lg:top-24"
                        :subtotal="cart.subtotal"
                        :discount-amount="cart.discount_amount"
                        :total="cart.total"
                        :applied-promotion="cart.applied_promotion"
                        :checkout-disabled="hasUnavailableItem || isMutating"
                    />
                </div>
            </div>
        </template>

        <Card v-else class="flex flex-col items-center justify-center border-dashed py-20 text-center">
            <div class="flex size-16 items-center justify-center rounded-full bg-muted">
                <ShoppingBag class="size-7 text-muted-foreground" />
            </div>
            <h2 class="mt-4 font-heading text-xl font-semibold">{{ t('cart.empty') }}</h2>
            <p class="mt-1.5 max-w-sm text-sm text-muted-foreground">
                {{ t('cart.emptyDescription') }}
            </p>
            <Button as-child class="mt-6" size="lg">
                <Link href="/products">
                    {{ t('cart.emptyAction') }}
                    <ArrowRight class="size-4" />
                </Link>
            </Button>
        </Card>
    </div>
</template>
