<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router, usePage } from '@inertiajs/vue3';
import { CreditCard, RefreshCw } from 'lucide-vue-next';
import OperationsFindingsTable from '@/components/admin/operations/OperationsFindingsTable.vue';
import OrderTimelineOrder from '@/components/admin/orders/OrderTimelineOrder.vue';
import OrderTimelineProduction from '@/components/admin/orders/OrderTimelineProduction.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatAdminStamp } from '@/lib/adminStamp';
import { formatPrice } from '@/lib/formatPrice';
import type { OrderEvent, OrderPaymentStatus, OrderStatus, OrderTimeline } from '@/types/order';
import { orderNumber } from '@/types/production';

defineOptions({ layout: AdminLayout });

const props = defineProps<{ timeline: OrderTimeline }>();

const page = usePage();
const isRechecking = shallowRef(false);
const isReloading = shallowRef(false);

const orderId = computed(() => props.timeline.order.id);

/** The answer of the payment recheck this page just asked for. */
const recheck = computed(() => {
    const answer = page.flash.recheck as { status: OrderStatus; payment_status: OrderPaymentStatus } | undefined;
    return answer ?? null;
});

/** Who moved the order: the actor type, and the user behind an admin or supplier event. */
function actor(event: OrderEvent): string {
    return event.actor_id === null ? event.actor_type : `${event.actor_type} #${event.actor_id}`;
}

/** The few bounded values of an event, as `key: value` pairs. */
function details(event: OrderEvent): string {
    return Object.entries(event.details ?? {})
        .map(([key, value]) => `${key}: ${value ?? '—'}`)
        .join(', ');
}

function recheckPayment() {
    router.post(
        `/admin/orders/${orderId.value}/payment-recheck`,
        {},
        {
            preserveScroll: true,
            onStart: () => (isRechecking.value = true),
            onFinish: () => (isRechecking.value = false),
        },
    );
}

function reload() {
    router.reload({
        onStart: () => (isReloading.value = true),
        onFinish: () => (isReloading.value = false),
    });
}
</script>

<template>
    <section class="max-w-7xl space-y-4">
        <AdminPageHeader :title="orderNumber(orderId)" breakpoint="lg">
            <template #actions>
                <!-- Asks Mollie now, the way the webhook would have; recorded with the admin's user id. -->
                <Button variant="outline" size="sm" :disabled="isRechecking" @click="recheckPayment">
                    <CreditCard class="size-4" />
                    {{ isRechecking ? 'Asking Mollie...' : 'Recheck payment' }}
                </Button>
                <Button variant="outline" size="sm" :disabled="isReloading" @click="reload">
                    <RefreshCw :class="['size-4', isReloading && 'animate-spin']" />
                    Reload
                </Button>
            </template>
        </AdminPageHeader>

        <Alert v-if="recheck" variant="info">
            Recheck answer: the order is {{ recheck.status }}, the payment {{ recheck.payment_status }}.
        </Alert>

        <OrderTimelineOrder :order="timeline.order" :payment-status="timeline.payment_status" />

        <h2 class="pt-2 text-lg font-semibold">Payments</h2>
        <Card v-if="timeline.order.payments.length === 0" class="p-4 text-sm text-muted-foreground">
            No payment was started.
        </Card>
        <Card v-else class="overflow-x-auto">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Payment</TableHead>
                        <TableHead>Mollie id</TableHead>
                        <TableHead>Status</TableHead>
                        <TableHead>Amount</TableHead>
                        <TableHead>Started</TableHead>
                        <TableHead>Last changed</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="payment in timeline.order.payments" :key="payment.id">
                        <TableCell>#{{ payment.id }}</TableCell>
                        <TableCell class="font-mono text-xs">{{ payment.mollie_payment_id }}</TableCell>
                        <TableCell>{{ payment.status }}</TableCell>
                        <TableCell class="whitespace-nowrap">{{ formatPrice(payment.amount_cents) }}</TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(payment.created_at) }}
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(payment.updated_at) }}
                        </TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </Card>

        <h2 class="pt-2 text-lg font-semibold">Production</h2>
        <OrderTimelineProduction :request="timeline.production_request" :jobs="timeline.production_jobs" />

        <h2 class="pt-2 text-lg font-semibold">History</h2>
        <Card v-if="timeline.events.length === 0" class="p-4 text-sm text-muted-foreground">
            No event was recorded for this order.
        </Card>
        <Card v-else class="overflow-x-auto">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>When</TableHead>
                        <TableHead>Event</TableHead>
                        <TableHead>Actor</TableHead>
                        <TableHead>Cause</TableHead>
                        <TableHead>Details</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="event in timeline.events" :key="event.id">
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(event.occurred_at) }}
                        </TableCell>
                        <TableCell class="font-medium">{{ event.kind }}</TableCell>
                        <TableCell>{{ actor(event) }}</TableCell>
                        <TableCell class="text-muted-foreground">{{ event.cause ?? '—' }}</TableCell>
                        <TableCell class="text-muted-foreground">{{ details(event) || '—' }}</TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </Card>

        <h2 class="pt-2 text-lg font-semibold">Open findings</h2>
        <Card v-if="timeline.findings.length === 0" class="p-4 text-sm text-muted-foreground">
            Nothing about this order is stuck.
        </Card>
        <OperationsFindingsTable v-else :findings="timeline.findings" />
    </section>
</template>
