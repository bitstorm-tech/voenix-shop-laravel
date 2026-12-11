<script setup lang="ts">
import { Download, ShieldAlert, Truck } from 'lucide-vue-next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { formatAdminStamp } from '@/lib/adminStamp';
import type { OrderTimeline, TimelineJob } from '@/types/order';
import { jobDocumentUrl } from '@/types/production';

defineProps<{
    request: OrderTimeline['production_request'];
    jobs: OrderTimeline['production_jobs'];
}>();

/** A cancelled order's jobs leave the open job list, so the timeline offers their two actions. */
const emit = defineEmits<{
    ship: [job: TimelineJob];
    release: [job: TimelineJob];
}>();

/** A stamp, or the dash of a stage that has not happened. */
const stamp = (value: string | null) => formatAdminStamp(value) ?? '—';
</script>

<template>
    <div class="space-y-3" data-testid="timeline-production">
        <Card v-if="request === null" class="p-4 text-sm text-muted-foreground">
            No production was requested: the order is not paid.
        </Card>

        <template v-else>
            <Card class="p-4 text-sm">
                <p class="font-medium">Production request #{{ request.id }}</p>
                <p class="text-muted-foreground">
                    Requested {{ stamp(request.created_at) }} · split {{ stamp(request.processed_at) }} · attempts
                    {{ request.attempt_count }} · error {{ request.last_error_code ?? '—' }}
                </p>
                <p v-if="request.cancelled_at" class="font-medium text-destructive">
                    Stopped {{ stamp(request.cancelled_at) }}: the order was cancelled.
                </p>
            </Card>

            <p v-if="jobs.length === 0" class="text-sm text-muted-foreground">
                The request has not been split into jobs yet.
            </p>

            <Card v-for="job in jobs" :key="job.id" class="space-y-2 p-4 text-sm" data-testid="timeline-job">
                <div class="flex flex-wrap items-center gap-2">
                    <p class="font-medium">Job #{{ job.id }}</p>
                    <Badge variant="muted">{{ job.fulfillment_channel }}</Badge>
                    <span class="text-muted-foreground">Supplier #{{ job.supplier_id }}</span>
                    <div class="ml-auto flex flex-wrap items-center gap-2">
                        <!-- A plain link: the server answers the PDF, or sends the admin back with the reason. -->
                        <Button
                            v-if="job.fulfillment_channel === 'SFTP' && job.generated_at !== null"
                            as="a"
                            :href="jobDocumentUrl(job.id)"
                            variant="outline"
                            size="sm"
                        >
                            <Download class="size-4" />
                            Document
                        </Button>
                        <Button
                            v-if="job.production_spod_order?.create_state === 'OUTCOME_UNKNOWN'"
                            variant="outline"
                            size="sm"
                            @click="emit('release', job)"
                        >
                            <ShieldAlert class="size-4" />
                            Release
                        </Button>
                        <Button
                            v-if="job.prepared_at !== null && job.shipped_at === null"
                            variant="outline"
                            size="sm"
                            @click="emit('ship', job)"
                        >
                            <Truck class="size-4" />
                            Mark as shipped
                        </Button>
                    </div>
                </div>
                <p class="text-muted-foreground">
                    Generated {{ stamp(job.generated_at) }} (attempts {{ job.generation_attempt_count }}, error
                    {{ job.last_generation_error_code ?? '—' }}) · prepared {{ stamp(job.prepared_at) }} · shipped
                    {{ stamp(job.shipped_at) }}
                </p>
                <p v-if="job.shipped_at !== null" class="text-muted-foreground">
                    Shipped by {{ job.shipped_by_channel ?? `user #${job.shipped_by_user_id ?? '—'}` }} · carrier
                    {{ job.shipping_carrier ?? '—' }} · tracking {{ job.tracking_number ?? '—' }}
                </p>
                <p v-for="delivery in job.production_deliveries" :key="delivery.id" class="text-muted-foreground">
                    Delivery #{{ delivery.id }} to destination #{{ delivery.production_destination_id }}: delivered
                    {{ stamp(delivery.delivered_at) }} · attempts {{ delivery.attempt_count }} · error
                    {{ delivery.last_error_code ?? '—' }}
                </p>
                <p v-if="job.production_spod_order" class="text-muted-foreground">
                    SPOD order {{ job.production_spod_order.external_reference ?? '(not created)' }}: create state
                    {{ job.production_spod_order.create_state }} (ambiguous
                    {{ job.production_spod_order.create_ambiguous_count }}) · attempts
                    {{ job.production_spod_order.attempt_count }} · error
                    {{ job.production_spod_order.last_error_code ?? '—' }} · confirmed
                    {{ stamp(job.production_spod_order.confirmed_at) }} · remote state
                    {{ job.production_spod_order.remote_state ?? '—' }}
                </p>
            </Card>
        </template>
    </div>
</template>
