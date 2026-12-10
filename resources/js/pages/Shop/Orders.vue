<script setup lang="ts">
import { Link, router, usePage } from '@inertiajs/vue3';
import { shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { ChevronDown, Package } from 'lucide-vue-next';
import OrderDetails from '@/components/shop/orders/OrderDetails.vue';
import OrderStatusBadge from '@/components/shop/orders/OrderStatusBadge.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useToast } from '@/composables/useToast';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { formatPrice } from '@/lib/formatPrice';
import { useEditorStore } from '@/stores/shop/editor';
import type { Order, OrderItem } from '@/types/order';
import type { SharedProps } from '@/types/shop';
import { printImageUrl } from '@/lib/images';

defineOptions({ layout: ShopLayout });

defineProps<{ orders: Order[] }>();

const { t, locale } = useI18n();
const page = usePage<SharedProps>();
const editorStore = useEditorStore();
const { toast } = useToast();

const addingItemId = shallowRef<number | null>(null);
/** The ordered line whose print image is gone, while the fresh-upload offer for it is shown. */
const freshUploadItem = shallowRef<OrderItem | null>(null);
const expandedOrderIds = shallowRef<Set<number>>(new Set());

function formatDate(value: string) {
    return new Date(value).toLocaleDateString(locale.value === 'en' ? 'en-US' : 'de-DE', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
    });
}

function formatShippingCost(shippingCost: number) {
    return shippingCost === 0 ? t('orders.shippingFree') : formatPrice(shippingCost);
}

function getItemSummary(order: Order) {
    return order.items.map((item) => `${item.article_name} (${item.variant_name}) x${item.quantity}`).join(', ');
}

function isOrderExpanded(orderId: number) {
    return expandedOrderIds.value.has(orderId);
}

function getOrderToggleLabel(orderId: number) {
    return isOrderExpanded(orderId) ? t('orders.hideDetails') : t('orders.showDetails');
}

function toggleOrderDetails(orderId: number) {
    const next = new Set(expandedOrderIds.value);
    if (next.has(orderId)) {
        next.delete(orderId);
    } else {
        next.add(orderId);
    }
    expandedOrderIds.value = next;
}

/**
 * The print image of that ordered line cannot be printed any more, so a retry would fail the same
 * way. The offer is a fresh upload: an empty draft for the same article and variant.
 */
function startFreshUpload(item: OrderItem) {
    const draft = editorStore.createDraftFromProduct({
        articleType: item.article_type,
        articleId: item.article_id,
        variantId: item.variant_id,
    });
    freshUploadItem.value = null;
    router.visit(`/editor/${draft.id}`);
}

function reorderItem(item: OrderItem) {
    freshUploadItem.value = null;
    router.post(
        `/cart/order-items/${item.order_item_id}`,
        {},
        {
            preserveScroll: true,
            onStart: () => (addingItemId.value = item.order_item_id),
            onSuccess: () => toast({ title: t('orders.reorderSuccess'), variant: 'success' }),
            onError: (errors) => {
                const imageGone = errors.order_item === 'CART_IMAGE_UNAVAILABLE';
                if (imageGone) {
                    freshUploadItem.value = item;
                }
                toast({
                    title: t(imageGone ? 'orders.reorderImageUnavailable' : 'orders.reorderError'),
                    variant: 'destructive',
                });
            },
            onFinish: () => (addingItemId.value = null),
        },
    );
}

async function redesignItem(item: OrderItem) {
    addingItemId.value = item.order_item_id;

    try {
        const response = await fetch(printImageUrl(item.image_id, 1600));
        if (!response.ok) {
            toast({
                title: t(response.status === 404 ? 'orders.redesignImageUnavailable' : 'orders.redesignError'),
                variant: 'destructive',
            });
            return;
        }
        const draft = editorStore.createDraftFromOriginalImage({
            articleType: item.article_type,
            articleId: item.article_id,
            variantId: item.variant_id,
            imageBlob: await response.blob(),
        });
        router.visit(`/editor/${draft.id}`);
    } catch {
        toast({ title: t('orders.redesignError'), variant: 'destructive' });
    } finally {
        addingItemId.value = null;
    }
}
</script>

<template>
    <div class="space-y-6 pb-12">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
            <div>
                <h1 class="font-heading text-2xl font-bold tracking-tight sm:text-3xl">{{ t('orders.title') }}</h1>
                <p class="mt-2 max-w-2xl text-sm text-muted-foreground">{{ t('orders.subtitle') }}</p>
            </div>

            <Button v-if="page.props.auth.user" as-child variant="outline">
                <Link href="/profile">{{ t('orders.profileAction') }}</Link>
            </Button>
        </div>

        <Alert v-if="freshUploadItem" variant="destructive" data-testid="order-fresh-upload-offer">
            <p class="m-0 text-sm">{{ t('orders.reorderImageUnavailable') }}</p>
            <div class="mt-3 flex flex-wrap gap-2">
                <Button size="sm" @click="startFreshUpload(freshUploadItem)">
                    {{ t('orders.reorderFreshUpload') }}
                </Button>
                <Button size="sm" variant="outline" @click="freshUploadItem = null">
                    {{ t('orders.reorderDismiss') }}
                </Button>
            </div>
        </Alert>

        <Card v-if="orders.length === 0" class="border-dashed bg-muted/30 px-6 py-16 text-center">
            <div class="mx-auto flex size-14 items-center justify-center rounded-full bg-background shadow-sm">
                <Package class="size-6 text-muted-foreground" />
            </div>
            <h2 class="mt-5 text-xl font-semibold">{{ t('orders.emptyTitle') }}</h2>
            <p class="mx-auto mt-2 max-w-md text-sm text-muted-foreground">{{ t('orders.emptyDescription') }}</p>

            <Button as-child class="mt-6">
                <Link href="/products">{{ t('orders.emptyAction') }}</Link>
            </Button>
        </Card>

        <template v-else>
            <div class="space-y-4 lg:hidden">
                <Card v-for="order in orders" :key="order.order_id" as="article" class="bg-card p-5 shadow-sm">
                    <div
                        role="button"
                        tabindex="0"
                        class="cursor-pointer rounded-lg outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring"
                        :aria-expanded="isOrderExpanded(order.order_id)"
                        :aria-label="getOrderToggleLabel(order.order_id)"
                        @click="toggleOrderDetails(order.order_id)"
                        @keydown.enter.prevent="toggleOrderDetails(order.order_id)"
                        @keydown.space.prevent="toggleOrderDetails(order.order_id)"
                    >
                        <div class="flex items-start justify-between gap-4">
                            <div>
                                <p class="m-0 text-xs uppercase tracking-[0.18em] text-muted-foreground">
                                    {{ t('orders.orderNumber') }}
                                </p>
                                <p class="mt-1 flex items-center gap-2 text-lg font-semibold">
                                    <ChevronDown
                                        class="size-4 shrink-0 transition-transform"
                                        :class="isOrderExpanded(order.order_id) ? 'rotate-180' : '-rotate-90'"
                                    />
                                    <span>#{{ order.order_id }}</span>
                                </p>
                            </div>

                            <div class="text-right">
                                <p class="m-0 text-xs uppercase tracking-[0.18em] text-muted-foreground">
                                    {{ t('orders.total') }}
                                </p>
                                <p class="mt-1 font-semibold tabular-nums">{{ formatPrice(order.total) }}</p>
                            </div>
                        </div>

                        <div class="mt-4 flex flex-wrap gap-2">
                            <OrderStatusBadge
                                :status="order.status"
                                :payment-status="order.payment_status"
                                :shipping-status="order.shipping_status"
                            />
                        </div>

                        <dl class="mt-4 grid grid-cols-2 gap-3 text-sm">
                            <div>
                                <dt class="text-muted-foreground">{{ t('orders.orderDate') }}</dt>
                                <dd class="mt-1 font-medium">{{ formatDate(order.created_at) }}</dd>
                            </div>
                            <div>
                                <dt class="text-muted-foreground">{{ t('orders.shipping') }}</dt>
                                <dd class="mt-1 font-medium">{{ formatShippingCost(order.shipping_cost) }}</dd>
                            </div>
                        </dl>
                    </div>

                    <div v-if="isOrderExpanded(order.order_id)" class="mt-4 border-t border-border pt-4">
                        <p class="m-0 mb-3 text-sm font-medium">{{ t('orders.details') }}</p>
                        <OrderDetails
                            :order="order"
                            :adding-item-id="addingItemId"
                            @reorder-item="reorderItem"
                            @redesign-item="redesignItem"
                        />
                    </div>
                </Card>
            </div>

            <Card class="hidden overflow-hidden bg-card shadow-sm lg:block">
                <Table>
                    <TableHeader>
                        <TableRow class="hover:bg-transparent">
                            <TableHead class="px-4">{{ t('orders.orderNumber') }}</TableHead>
                            <TableHead>{{ t('orders.orderDate') }}</TableHead>
                            <TableHead>{{ t('orders.items') }}</TableHead>
                            <TableHead>{{ t('orders.statusLabel') }}</TableHead>
                            <TableHead class="px-4 text-right">{{ t('orders.total') }}</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <template v-for="order in orders" :key="order.order_id">
                            <TableRow
                                role="button"
                                tabindex="0"
                                class="cursor-pointer outline-none focus-visible:bg-muted/40 focus-visible:ring-2 focus-visible:ring-ring"
                                :aria-expanded="isOrderExpanded(order.order_id)"
                                :aria-label="getOrderToggleLabel(order.order_id)"
                                @click="toggleOrderDetails(order.order_id)"
                                @keydown.enter.prevent="toggleOrderDetails(order.order_id)"
                                @keydown.space.prevent="toggleOrderDetails(order.order_id)"
                            >
                                <TableCell class="px-4 align-top font-medium">
                                    <span class="inline-flex items-center gap-2">
                                        <ChevronDown
                                            class="size-4 shrink-0 text-muted-foreground transition-transform"
                                            :class="isOrderExpanded(order.order_id) ? 'rotate-180' : '-rotate-90'"
                                        />
                                        <span>#{{ order.order_id }}</span>
                                    </span>
                                </TableCell>
                                <TableCell class="align-top text-muted-foreground">
                                    {{ formatDate(order.created_at) }}
                                </TableCell>
                                <TableCell class="max-w-[28rem] align-top">
                                    <p class="m-0 whitespace-normal break-words">{{ getItemSummary(order) }}</p>
                                    <p class="mt-1 text-xs text-muted-foreground">
                                        {{
                                            t('orders.shippingSummary', {
                                                shipping: formatShippingCost(order.shipping_cost),
                                            })
                                        }}
                                    </p>
                                </TableCell>
                                <TableCell class="align-top">
                                    <OrderStatusBadge
                                        :status="order.status"
                                        :payment-status="order.payment_status"
                                        :shipping-status="order.shipping_status"
                                    />
                                </TableCell>
                                <TableCell class="px-4 text-right align-top font-semibold tabular-nums">
                                    {{ formatPrice(order.total) }}
                                </TableCell>
                            </TableRow>
                            <TableRow v-if="isOrderExpanded(order.order_id)" class="hover:bg-transparent">
                                <TableCell colspan="5" class="px-4 pb-6 pt-4">
                                    <OrderDetails
                                        :order="order"
                                        :adding-item-id="addingItemId"
                                        @reorder-item="reorderItem"
                                        @redesign-item="redesignItem"
                                    />
                                </TableCell>
                            </TableRow>
                        </template>
                    </TableBody>
                </Table>
            </Card>
        </template>
    </div>
</template>
