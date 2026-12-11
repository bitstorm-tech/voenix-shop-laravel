<script setup lang="ts">
import { shallowRef } from 'vue';
import { Link, router } from '@inertiajs/vue3';
import { RefreshCw } from 'lucide-vue-next';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatAdminStamp } from '@/lib/adminStamp';
import { orderNumber, type StagingSpodOrder } from '@/types/production';

defineOptions({ layout: AdminLayout });

defineProps<{ orders: StagingSpodOrder[] }>();

type SimulatedEvent = 'shipment-sent' | 'order-cancelled';

const EVENTS: { event: SimulatedEvent; label: string }[] = [
    { event: 'shipment-sent', label: 'Shipment sent' },
    { event: 'order-cancelled', label: 'Order cancelled' },
];

const isReloading = shallowRef(false);
/** `jobId:event` of the call that is running, so only its button waits. */
const running = shallowRef<string | null>(null);

function reload() {
    router.reload({
        onStart: () => (isReloading.value = true),
        onFinish: () => (isReloading.value = false),
    });
}

function simulate(order: StagingSpodOrder, event: SimulatedEvent) {
    router.post(
        '/admin/spod-simulations',
        { job_id: order.job_id, event },
        {
            preserveScroll: true,
            onStart: () => (running.value = `${order.job_id}:${event}`),
            onFinish: () => (running.value = null),
        },
    );
}

function state(order: StagingSpodOrder): string {
    if (order.shipped_at !== null) return 'SHIPPED';
    return order.remote_state ?? (order.confirmed_at === null ? 'CREATED' : 'CONFIRMED');
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="SPOD Simulation" breakpoint="lg">
            <template #actions>
                <Button variant="outline" size="sm" :disabled="isReloading" @click="reload">
                    <RefreshCw :class="['size-4', isReloading && 'animate-spin']" />
                    Reload
                </Button>
            </template>
        </AdminPageHeader>

        <p class="text-sm text-muted-foreground">
            SPOD orders of suppliers whose destination talks to the Spreadconnect staging installation. A simulation
            makes Spreadconnect send the webhook event as if it happened; the order at Spreadconnect itself does not
            change. "Needs action" cannot be simulated.
        </p>

        <Card v-if="orders.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No SPOD order of a staging destination.
        </Card>

        <Card v-else class="overflow-hidden">
            <div class="overflow-x-auto">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>Order</TableHead>
                            <TableHead>Spreadconnect ID</TableHead>
                            <TableHead>Created</TableHead>
                            <TableHead>State</TableHead>
                            <TableHead class="text-right">Simulate</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow v-for="order in orders" :key="order.job_id">
                            <TableCell>
                                <Link :href="`/admin/orders/${order.order_id}`" class="font-medium hover:underline">
                                    {{ orderNumber(order.order_id) }}
                                </Link>
                                <span class="ml-1 text-muted-foreground">job {{ order.job_id }}</span>
                            </TableCell>
                            <TableCell class="font-mono">{{ order.spod_order_id }}</TableCell>
                            <TableCell>{{ formatAdminStamp(order.created_at) }}</TableCell>
                            <TableCell>
                                <Badge>{{ state(order) }}</Badge>
                            </TableCell>
                            <TableCell class="space-x-2 text-right whitespace-nowrap">
                                <Button
                                    v-for="item in EVENTS"
                                    :key="item.event"
                                    variant="outline"
                                    size="sm"
                                    :disabled="running !== null"
                                    :data-testid="`simulate-${item.event}-${order.job_id}`"
                                    @click="simulate(order, item.event)"
                                >
                                    {{ running === `${order.job_id}:${item.event}` ? 'Sending...' : item.label }}
                                </Button>
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>
            </div>
        </Card>
    </section>
</template>
