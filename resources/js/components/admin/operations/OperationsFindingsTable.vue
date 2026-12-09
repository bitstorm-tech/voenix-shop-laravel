<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Badge } from '@/components/ui/badge';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { formatAdminStamp } from '@/lib/adminStamp';
import type { FindingKind, OperationsFinding } from '@/types/operations';
import { orderNumber } from '@/types/production';

interface Props {
    findings: OperationsFinding[];
    /** Whether the list is the resolved one, which adds the column of when a finding resolved. */
    resolved?: boolean;
}

withDefaults(defineProps<Props>(), { resolved: false });

/** What each kind means, worded for an operator; the code itself is shown underneath. */
const KIND_LABELS: Record<FindingKind, string> = {
    PAYMENT_UNRESOLVED: 'Payment unresolved for over an hour',
    PAYMENT_PAID_ORDER_UNPAID: 'Payment paid, order not paid',
    PAYMENT_CHARGEBACK: 'Payment chargeback reported',
    PRODUCTION_REQUEST_STALLED: 'Production request not split',
    JOB_GENERATION_STALLED: 'Production document not generated',
    JOB_WITHOUT_DESTINATION: 'Production job without destination',
    DELIVERY_STALLED: 'Document not delivered',
    SPOD_SUBMISSION_STALLED: 'SPOD order not submitted',
    SPOD_QUARANTINED: 'SPOD job quarantined',
    SPOD_REMOTE_ATTENTION: 'SPOD order needs attention',
    SHIPMENT_OVERDUE: 'Not shipped for seven days',
    SUPPLIER_WITHOUT_DESTINATION: 'Supplier without enabled destination',
    EMAIL_STALLED: 'Mail not delivered',
    EMAIL_FAILED_PERMANENTLY: 'Mail failed permanently',
};
</script>

<template>
    <Card class="overflow-hidden">
        <div class="overflow-x-auto">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Kind</TableHead>
                        <TableHead>Subject</TableHead>
                        <TableHead>Order</TableHead>
                        <TableHead>Since</TableHead>
                        <TableHead>Attempts</TableHead>
                        <TableHead>Error code</TableHead>
                        <TableHead>Alerted</TableHead>
                        <TableHead v-if="resolved">Resolved</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="finding in findings" :key="finding.id" data-testid="finding-row">
                        <TableCell class="min-w-48">
                            <p class="font-medium text-foreground">{{ KIND_LABELS[finding.kind] }}</p>
                            <p class="text-sm text-muted-foreground">{{ finding.kind }}</p>
                        </TableCell>
                        <TableCell class="whitespace-nowrap">
                            <Badge variant="muted">{{ finding.subject_type }}</Badge>
                            #{{ finding.subject_id }}
                        </TableCell>
                        <TableCell class="whitespace-nowrap">
                            <Link
                                v-if="finding.order_id !== null"
                                :href="`/admin/orders/${finding.order_id}`"
                                class="font-medium text-primary underline-offset-4 hover:underline"
                            >
                                {{ orderNumber(finding.order_id) }}
                            </Link>
                            <span v-else class="text-muted-foreground">—</span>
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(finding.since) }}
                        </TableCell>
                        <TableCell class="text-muted-foreground">{{ finding.attempt_count ?? '—' }}</TableCell>
                        <TableCell class="text-muted-foreground">{{ finding.last_error_code ?? '—' }}</TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(finding.alerted_at) ?? 'No' }}
                        </TableCell>
                        <TableCell v-if="resolved" class="whitespace-nowrap text-muted-foreground">
                            {{ formatAdminStamp(finding.resolved_at) }}
                        </TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </div>
    </Card>
</template>
