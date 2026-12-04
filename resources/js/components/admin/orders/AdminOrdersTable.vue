<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Badge } from '@/components/ui/badge';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { formatAdminStamp } from '@/lib/adminStamp';
import { formatPrice } from '@/lib/formatPrice';
import type { AdminOrderRow, OrderShippingStatus } from '@/types/order';
import { orderNumber } from '@/types/production';

defineProps<{ orders: AdminOrderRow[] }>();

const SHIPPING_BADGES: Record<OrderShippingStatus, { label: string; variant: 'success' | 'warning' | 'muted' }> = {
    SHIPPED: { label: 'Shipped', variant: 'success' },
    PARTIALLY_SHIPPED: { label: 'Partially shipped', variant: 'warning' },
    OPEN: { label: 'Open', variant: 'muted' },
};
</script>

<template>
    <Card class="overflow-hidden">
        <div class="overflow-x-auto">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Order</TableHead>
                        <TableHead>Placed</TableHead>
                        <TableHead>Status</TableHead>
                        <TableHead>Payment</TableHead>
                        <TableHead>Shipping</TableHead>
                        <TableHead>Total</TableHead>
                        <TableHead>E-mail</TableHead>
                        <TableHead>Open findings</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="order in orders" :key="order.order_id" data-testid="order-row">
                        <TableCell class="whitespace-nowrap">
                            <Link
                                :href="`/admin/orders/${order.order_id}`"
                                class="font-medium text-primary underline-offset-4 hover:underline"
                            >
                                {{ orderNumber(order.order_id) }}
                            </Link>
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(order.created_at) }}
                        </TableCell>
                        <TableCell>
                            <Badge variant="muted">{{ order.status }}</Badge>
                        </TableCell>
                        <TableCell class="text-muted-foreground">{{ order.payment_status ?? '—' }}</TableCell>
                        <TableCell class="whitespace-nowrap">
                            <Badge
                                v-if="order.shipping_status !== null"
                                :variant="SHIPPING_BADGES[order.shipping_status].variant"
                            >
                                {{ SHIPPING_BADGES[order.shipping_status].label }}
                            </Badge>
                            <span v-else class="text-muted-foreground">—</span>
                        </TableCell>
                        <TableCell class="whitespace-nowrap">{{ formatPrice(order.total) }}</TableCell>
                        <TableCell class="text-muted-foreground">{{ order.email }}</TableCell>
                        <TableCell>
                            <Badge v-if="order.open_findings > 0" variant="warning">
                                {{ order.open_findings }}
                            </Badge>
                            <span v-else class="text-muted-foreground">0</span>
                        </TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </div>
    </Card>
</template>
