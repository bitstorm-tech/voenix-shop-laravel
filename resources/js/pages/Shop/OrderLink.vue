<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';
import { useI18n } from 'vue-i18n';
import OrderDetails from '@/components/shop/orders/OrderDetails.vue';
import OrderStatusBadge from '@/components/shop/orders/OrderStatusBadge.vue';
import { orderDisplayStatus } from '@/components/shop/orders/orderDisplayStatus';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { formatPrice } from '@/lib/formatPrice';
import type { Order } from '@/types/order';

defineOptions({ layout: ShopLayout });

/**
 * The permanent link from the confirmation mail. `null` is every miss alike: unknown and malformed
 * tokens are the same answer, so the page can only say "this link is not valid". It is a record,
 * not the payment return page, so it neither polls nor retries.
 */
defineProps<{ order: Order | null }>();

const { t, locale } = useI18n();

function formatDate(value: string) {
    return new Date(value).toLocaleDateString(locale.value === 'en' ? 'en-US' : 'de-DE', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
    });
}
</script>

<template>
    <!-- The token sits in the path, so nothing this page loads or links to may carry it along. -->
    <Head>
        <meta name="referrer" content="no-referrer" />
    </Head>

    <div class="space-y-6 pb-12">
        <template v-if="order">
            <div>
                <h1 class="font-heading text-2xl font-bold tracking-tight sm:text-3xl">
                    {{ t('orders.link.title', { orderId: order.order_id }) }}
                </h1>
                <p class="mt-2 max-w-2xl text-sm text-muted-foreground">{{ t('orders.link.subtitle') }}</p>
            </div>

            <Card as="article" class="bg-card p-5 shadow-sm" data-testid="order-link-card">
                <div class="flex flex-wrap items-start justify-between gap-4">
                    <div>
                        <p class="m-0 text-xs uppercase tracking-[0.18em] text-muted-foreground">
                            {{ t('orders.orderNumber') }}
                        </p>
                        <p class="mt-1 text-lg font-semibold">#{{ order.order_id }}</p>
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
                        <dt class="text-muted-foreground">{{ t('orders.statusLabel') }}</dt>
                        <dd class="mt-1 font-medium">
                            {{
                                t(
                                    `orders.displayStatus.${orderDisplayStatus(order.status, order.payment_status, order.shipping_status)}`,
                                )
                            }}
                        </dd>
                    </div>
                </dl>

                <div class="mt-6 border-t border-border pt-4">
                    <p class="m-0 mb-3 text-sm font-medium">{{ t('orders.details') }}</p>
                    <OrderDetails :order="order" readonly />
                </div>
            </Card>
        </template>

        <Card v-else class="border-dashed bg-muted/30 px-6 py-16 text-center" data-testid="order-link-invalid">
            <h1 class="font-heading text-xl font-semibold">{{ t('orders.link.invalidTitle') }}</h1>
            <p class="mx-auto mt-2 max-w-md text-sm text-muted-foreground">{{ t('orders.link.invalidDescription') }}</p>

            <Button as-child class="mt-6" variant="outline">
                <Link href="/">{{ t('orders.link.homeAction') }}</Link>
            </Button>
        </Card>
    </div>
</template>
