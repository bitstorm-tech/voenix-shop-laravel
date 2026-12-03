<script setup lang="ts">
import { computed } from 'vue';
import { Download, ShieldAlert, Truck } from 'lucide-vue-next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { type AdminJob, jobDocumentUrl, orderNumber, SHIPPING_CARRIER_LABELS } from '@/types/production';

const props = defineProps<{ jobs: AdminJob[] }>();

const emit = defineEmits<{
    (event: 'ship', job: AdminJob): void;
    (event: 'release', job: AdminJob): void;
}>();

interface Row {
    job: AdminJob;
    customerName: string;
    /** What the shipped line says, or `null` while the job is still open. */
    shippedNote: string | null;
    /** Why a job has no document yet, worded for an operator. `null` once the PDF exists. */
    generationNote: string | null;
    /** The partner's order id, its last reported state and code, or `null` on a job without a remote order. */
    remoteNote: string | null;
    /** Whether this job's document is something to wait for at all. */
    expectsPdf: boolean;
    /** A SPOD job the submission quarantined: only an admin's release lets the worker continue. */
    quarantined: boolean;
}

const rows = computed<Row[]>(() =>
    props.jobs.map((job) => ({
        job,
        customerName: `${job.customer_first_name} ${job.customer_last_name}`.trim(),
        shippedNote: shippedNote(job),
        // A SPOD job never produces a PDF, so "not generated yet" would be a permanent false alarm.
        generationNote: expectsPdf(job) && !job.pdf_available ? generationNote(job) : null,
        remoteNote: remoteNote(job),
        expectsPdf: expectsPdf(job),
        quarantined: job.create_state === 'OUTCOME_UNKNOWN',
    })),
);

function expectsPdf(job: AdminJob): boolean {
    return job.fulfillment_channel !== 'SPOD';
}

function remoteNote(job: AdminJob): string | null {
    const parts = [job.external_reference, job.remote_state, job.spod_error_code].filter(
        (part): part is string => part !== null,
    );

    return parts.length === 0 ? null : parts.join(' · ');
}

/**
 * The shipped line names who reported the shipment: a person clicked "Mark as shipped", or the
 * channel told us. The carrier the channel sent verbatim is shown next to the bounded one when the
 * two are not the same word.
 */
function shippedNote(job: AdminJob): string | null {
    if (job.shipped_at === null) {
        return null;
    }

    const carrierLabel = job.shipping_carrier === null ? null : SHIPPING_CARRIER_LABELS[job.shipping_carrier];
    const parts = [job.shipped_at.slice(0, 10)];
    if (carrierLabel !== null) parts.push(carrierLabel);
    if (job.shipping_carrier_reported !== null && job.shipping_carrier_reported !== carrierLabel) {
        parts.push(`reported as ${job.shipping_carrier_reported}`);
    }
    if (job.tracking_number !== null) parts.push(job.tracking_number);
    parts.push(job.shipped_by_channel === null ? 'reported manually' : `reported by ${job.shipped_by_channel}`);

    return parts.join(' · ');
}

/** An operator has to see whether a job is merely young or stuck, and on what. */
function generationNote(job: AdminJob): string {
    const attempts = `${job.generation_attempt_count} attempt${job.generation_attempt_count === 1 ? '' : 's'}`;

    return job.last_generation_error_code === null
        ? `${attempts}, no error reported`
        : `${attempts}, last error ${job.last_generation_error_code}`;
}
</script>

<template>
    <Card class="overflow-hidden">
        <div class="overflow-x-auto">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Order</TableHead>
                        <TableHead>Channel</TableHead>
                        <TableHead>Supplier</TableHead>
                        <TableHead>Customer</TableHead>
                        <TableHead>Status</TableHead>
                        <TableHead class="text-right">Actions</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow
                        v-for="{
                            job,
                            customerName,
                            shippedNote,
                            generationNote,
                            remoteNote,
                            expectsPdf,
                            quarantined,
                        } in rows"
                        :key="job.job_id"
                    >
                        <TableCell class="whitespace-nowrap text-foreground">
                            <p class="font-medium">{{ orderNumber(job.order_id) }}</p>
                            <p class="text-sm text-muted-foreground">{{ job.order_date }}</p>
                        </TableCell>
                        <TableCell class="min-w-40">
                            <Badge variant="muted" :data-testid="`job-channel-${job.job_id}`">
                                {{ job.fulfillment_channel }}
                            </Badge>
                            <p v-if="remoteNote" class="mt-1 text-sm text-muted-foreground">{{ remoteNote }}</p>
                        </TableCell>
                        <TableCell class="min-w-40 text-muted-foreground">{{ job.supplier.name }}</TableCell>
                        <TableCell class="min-w-40 text-muted-foreground">
                            <p class="text-foreground">{{ customerName }}</p>
                            <p class="text-sm">{{ job.shipping_postal_code }} {{ job.shipping_city }}</p>
                        </TableCell>
                        <TableCell class="min-w-48">
                            <Badge v-if="job.shipped_at" variant="success">Shipped</Badge>
                            <Badge v-else-if="expectsPdf && !job.pdf_available" variant="warning">
                                PDF in preparation
                            </Badge>
                            <Badge v-else variant="muted">Open</Badge>
                            <p v-if="shippedNote" class="mt-1 text-sm text-muted-foreground">{{ shippedNote }}</p>
                            <p v-if="generationNote" class="mt-1 text-sm text-muted-foreground">
                                {{ generationNote }}
                            </p>
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-right">
                            <div class="flex flex-wrap items-center justify-end gap-2">
                                <!-- A SPOD job has no document at all, so it gets no download button. -->
                                <template v-if="expectsPdf">
                                    <Button
                                        v-if="job.pdf_available"
                                        as="a"
                                        :href="jobDocumentUrl(job.job_id)"
                                        variant="outline"
                                        size="sm"
                                    >
                                        <Download class="size-4" />
                                        PDF
                                    </Button>
                                    <Button v-else variant="outline" size="sm" disabled>
                                        <Download class="size-4" />
                                        PDF
                                    </Button>
                                </template>
                                <Button
                                    v-if="quarantined"
                                    variant="outline"
                                    size="sm"
                                    :data-testid="`release-job-${job.job_id}`"
                                    @click="emit('release', job)"
                                >
                                    <ShieldAlert class="size-4" />
                                    Release
                                </Button>
                                <!-- A SPOD job's readiness is not in this list; the server refuses one that is not prepared. -->
                                <Button
                                    v-if="!job.shipped_at"
                                    size="sm"
                                    :disabled="expectsPdf && !job.pdf_available"
                                    @click="emit('ship', job)"
                                >
                                    <Truck class="size-4" />
                                    Mark as shipped
                                </Button>
                            </div>
                        </TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </div>
    </Card>
</template>
