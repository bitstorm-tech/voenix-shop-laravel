<script setup lang="ts">
import { Badge } from '@/components/ui/badge';
import { Card } from '@/components/ui/card';
import { formatAdminStamp } from '@/lib/adminStamp';
import { formatPrice } from '@/lib/formatPrice';
import type { AdminOrderAddress, OrderPaymentStatus, OrderTimeline } from '@/types/order';

defineProps<{ order: OrderTimeline['order']; paymentStatus: OrderPaymentStatus | null }>();

function addressLines(address: AdminOrderAddress): string[] {
    return [
        `${address.first_name} ${address.last_name}`,
        `${address.street} ${address.house_number}`,
        `${address.postal_code} ${address.city}`,
        address.country,
    ];
}
</script>

<template>
    <Card class="space-y-4 p-4" data-testid="timeline-order">
        <div class="flex flex-wrap items-center gap-2">
            <Badge variant="muted">{{ order.status }}</Badge>
            <span class="text-sm text-muted-foreground">Payment: {{ paymentStatus ?? 'none' }}</span>
        </div>

        <dl class="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2 lg:grid-cols-4">
            <div>
                <dt class="text-muted-foreground">Placed</dt>
                <dd>{{ formatAdminStamp(order.created_at) }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">Last changed</dt>
                <dd>{{ formatAdminStamp(order.updated_at) }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">Cart</dt>
                <dd>#{{ order.cart_id }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">Promotion</dt>
                <dd>{{ order.promotion_id === null ? '—' : `#${order.promotion_id}` }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">E-mail</dt>
                <dd>{{ order.email }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">Phone</dt>
                <dd>{{ order.phone ?? '—' }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">Shipping address</dt>
                <dd v-for="line in addressLines(order.shipping_address)" :key="line">{{ line }}</dd>
            </div>
            <div>
                <dt class="text-muted-foreground">Billing address</dt>
                <dd v-for="line in addressLines(order.billing_address)" :key="line">{{ line }}</dd>
            </div>
        </dl>

        <ul class="divide-y text-sm">
            <li v-for="item in order.order_items" :key="item.id" class="flex justify-between gap-4 py-2">
                <span>{{ item.quantity }}× {{ item.article_name }} ({{ item.variant_name }})</span>
                <span class="whitespace-nowrap">{{ formatPrice(item.price_cents + item.prompt_price_cents) }}</span>
            </li>
        </ul>

        <dl class="ml-auto grid max-w-xs grid-cols-2 gap-y-1 text-sm">
            <dt class="text-muted-foreground">Subtotal</dt>
            <dd class="text-right">{{ formatPrice(order.subtotal_cents) }}</dd>
            <dt class="text-muted-foreground">Shipping</dt>
            <dd class="text-right">{{ formatPrice(order.shipping_cost_cents) }}</dd>
            <dt class="text-muted-foreground">Discount</dt>
            <dd class="text-right">−{{ formatPrice(order.discount_cents) }}</dd>
            <dt class="font-medium">Total</dt>
            <dd class="text-right font-medium">{{ formatPrice(order.total_cents) }}</dd>
        </dl>
    </Card>
</template>
