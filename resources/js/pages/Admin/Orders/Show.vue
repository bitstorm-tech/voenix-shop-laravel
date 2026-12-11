<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router, usePage } from '@inertiajs/vue3';
import { Ban, CircleCheck, CreditCard, Download, RefreshCw } from 'lucide-vue-next';
import ReleaseSpodJobDialog from '@/components/admin/logistics/ReleaseSpodJobDialog.vue';
import OperationsFindingsTable from '@/components/admin/operations/OperationsFindingsTable.vue';
import OrderStatusChangeDialog from '@/components/admin/orders/OrderStatusChangeDialog.vue';
import OrderTimelineOrder from '@/components/admin/orders/OrderTimelineOrder.vue';
import OrderTimelineProduction from '@/components/admin/orders/OrderTimelineProduction.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import ShipJobDialog from '@/components/shared/ShipJobDialog.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatAdminStamp } from '@/lib/adminStamp';
import { formatPrice } from '@/lib/formatPrice';
import type { OrderEvent, OrderPaymentStatus, OrderStatus, OrderTimeline, TimelineJob } from '@/types/order';
import { orderNumber } from '@/types/production';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    timeline: OrderTimeline;
    /** The suppliers a production PDF can be rendered for now; `null` when the lines cannot be laid out. */
    production_supplier_ids: number[] | null;
}>();

const page = usePage();
const isRechecking = shallowRef(false);
const isReloading = shallowRef(false);

const orderId = computed(() => props.timeline.order.id);

/** The answer of the payment recheck this page just asked for. */
const recheck = computed(() => {
    const answer = page.flash.recheck as { status: OrderStatus; payment_status: OrderPaymentStatus } | undefined;
    return answer ?? null;
});

/** The answer of the manual status change; `payment_cancelled` is `null` when no payment was open. */
const statusChange = computed(() => {
    const answer = page.flash.status_change as { status: OrderStatus; payment_cancelled: boolean | null } | undefined;
    return answer ?? null;
});

/** The status the open change dialog moves the order to. */
const statusTarget = shallowRef<'PAID' | 'CANCELLED'>('CANCELLED');
const statusDialogOpen = shallowRef(false);

function openStatusChange(status: 'PAID' | 'CANCELLED') {
    statusTarget.value = status;
    statusDialogOpen.value = true;
}

/** The job the open ship or release dialog acts on, in the shape both dialogs take. */
const shipTarget = shallowRef<{ job_id: number; order_id: number } | null>(null);
const shipDialogOpen = shallowRef(false);
const releaseTarget = shallowRef<{ job_id: number; order_id: number } | null>(null);
const releaseDialogOpen = shallowRef(false);

function openShipDialog(job: TimelineJob) {
    shipTarget.value = { job_id: job.id, order_id: orderId.value };
    shipDialogOpen.value = true;
}

function openReleaseDialog(job: TimelineJob) {
    releaseTarget.value = { job_id: job.id, order_id: orderId.value };
    releaseDialogOpen.value = true;
}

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
                <Button
                    v-if="timeline.order.status === 'PENDING'"
                    variant="outline"
                    size="sm"
                    @click="openStatusChange('PAID')"
                >
                    <CircleCheck class="size-4" />
                    Mark as paid
                </Button>
                <Button
                    v-if="timeline.order.status !== 'CANCELLED'"
                    variant="outline"
                    size="sm"
                    @click="openStatusChange('CANCELLED')"
                >
                    <Ban class="size-4" />
                    Cancel order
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

        <Alert v-if="statusChange?.payment_cancelled === false" variant="warning">
            The order is now {{ statusChange.status }}, but its open Mollie payment could not be cancelled. Check the
            payment in Mollie so the customer does not pay it.
        </Alert>

        <OrderStatusChangeDialog v-model:open="statusDialogOpen" :order-id="orderId" :status="statusTarget" />
        <ShipJobDialog v-model:open="shipDialogOpen" :job="shipTarget" />
        <ReleaseSpodJobDialog
            v-model:open="releaseDialogOpen"
            :job="releaseTarget"
            :cancelled="timeline.production_request?.cancelled_at != null"
        />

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
        <OrderTimelineProduction
            :request="timeline.production_request"
            :jobs="timeline.production_jobs"
            @ship="openShipDialog"
            @release="openReleaseDialog"
        />

        <h2 class="pt-2 text-lg font-semibold">Production documents</h2>
        <Card v-if="production_supplier_ids === null" class="p-4 text-sm text-muted-foreground">
            The order carries production data no document can be laid out from.
        </Card>
        <Card v-else class="space-y-3 p-4">
            <p class="text-sm text-muted-foreground">
                Rendered from the order as it is now, one document per supplier. Nothing is stored and nothing is sent.
            </p>
            <div class="flex flex-wrap gap-2">
                <Button
                    v-for="supplierId in production_supplier_ids"
                    :key="supplierId"
                    as="a"
                    :href="`/admin/orders/${orderId}/production-pdfs/${supplierId}`"
                    variant="outline"
                    size="sm"
                >
                    <Download class="size-4" />
                    Supplier {{ supplierId }}
                </Button>
            </div>
        </Card>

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
                        <TableHead>Note</TableHead>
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
                        <TableCell class="whitespace-pre-wrap">{{ event.note ?? '—' }}</TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </Card>

        <h2 class="pt-2 text-lg font-semibold">Mails</h2>
        <Card v-if="timeline.mails.length === 0" class="p-4 text-sm text-muted-foreground">
            No mail was written about this order.
        </Card>
        <Card v-else class="overflow-x-auto">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Mail</TableHead>
                        <TableHead>Recipient</TableHead>
                        <TableHead>Queued</TableHead>
                        <TableHead>Sent</TableHead>
                        <TableHead>Attempts</TableHead>
                        <TableHead>Error code</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="mail in timeline.mails" :key="mail.id">
                        <TableCell class="font-medium">{{ mail.kind }}</TableCell>
                        <TableCell>{{ mail.recipients }}</TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(mail.created_at) }}
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            <template v-if="mail.sent_at">{{ formatAdminStamp(mail.sent_at) }}</template>
                            <template v-else-if="mail.failed_permanently_at">
                                Failed {{ formatAdminStamp(mail.failed_permanently_at) }}
                            </template>
                            <template v-else-if="mail.next_attempt_at">
                                Retry {{ formatAdminStamp(mail.next_attempt_at) }}
                            </template>
                            <template v-else>Due</template>
                        </TableCell>
                        <TableCell>{{ mail.attempt_count }}</TableCell>
                        <TableCell class="text-muted-foreground">{{ mail.last_error_code ?? '—' }}</TableCell>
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
