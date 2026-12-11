<script setup lang="ts">
import { computed } from 'vue';
import { Download, Truck } from 'lucide-vue-next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { jobDocumentUrl, orderNumber, SHIPPING_CARRIER_LABELS, type SupplierJob } from '@/types/production';

const props = defineProps<{ job: SupplierJob }>();

const emit = defineEmits<{
    (event: 'ship'): void;
}>();

const isShipped = computed(() => props.job.shipped_at !== null);
const customerName = computed(() => `${props.job.customer_first_name} ${props.job.customer_last_name}`.trim());
const carrierLabel = computed(() =>
    props.job.shipping_carrier === null ? null : SHIPPING_CARRIER_LABELS[props.job.shipping_carrier],
);
const shippedDate = computed(() => props.job.shipped_at?.slice(0, 10) ?? null);
</script>

<template>
    <Card class="space-y-4 p-4">
        <div class="flex flex-wrap items-start justify-between gap-2">
            <div>
                <p class="text-base font-semibold text-foreground">{{ orderNumber(job.order_id) }}</p>
                <p class="text-sm text-muted-foreground">Ordered on {{ job.order_date }}</p>
            </div>
            <Badge v-if="isShipped" variant="success">Shipped</Badge>
            <Badge v-else-if="!job.pdf_available" variant="warning">PDF in preparation</Badge>
            <Badge v-else variant="muted">Open</Badge>
        </div>

        <div class="text-sm text-foreground">
            <p class="font-medium">{{ customerName }}</p>
            <p class="text-muted-foreground">{{ job.shipping_street }} {{ job.shipping_house_number }}</p>
            <p class="text-muted-foreground">
                {{ job.shipping_postal_code }} {{ job.shipping_city }}, {{ job.shipping_country }}
            </p>
        </div>

        <ul v-if="job.items.length > 0" class="space-y-1 text-sm">
            <li v-for="(item, index) in job.items" :key="index" class="flex justify-between gap-4">
                <span>
                    {{ item.article_name }} — {{ item.variant_name }}
                    <span v-if="item.supplier_article_number" class="text-muted-foreground">
                        ({{ item.supplier_article_number }})
                    </span>
                </span>
                <span class="shrink-0 tabular-nums text-muted-foreground">×{{ item.quantity }}</span>
            </li>
        </ul>
        <p v-else class="text-sm text-muted-foreground">
            The item list appears as soon as the production document has been generated.
        </p>

        <p v-if="isShipped" class="text-sm text-muted-foreground">
            Shipped on {{ shippedDate }}<template v-if="carrierLabel"> via {{ carrierLabel }}</template
            ><template v-if="job.tracking_number">, tracking {{ job.tracking_number }}</template>.
        </p>

        <div class="flex flex-wrap items-center gap-2">
            <Button v-if="job.pdf_available" as="a" :href="jobDocumentUrl(job.job_id)" variant="outline" size="sm">
                <Download class="size-4" />
                Download PDF
            </Button>
            <Button v-else variant="outline" size="sm" disabled>
                <Download class="size-4" />
                Download PDF
            </Button>

            <Button v-if="!isShipped" size="sm" :disabled="!job.pdf_available" @click="emit('ship')">
                <Truck class="size-4" />
                Mark as shipped
            </Button>

            <p v-if="!job.pdf_available" class="text-sm text-muted-foreground">
                The production document has not been generated yet. This job can be printed and shipped once it is
                available.
            </p>
        </div>
    </Card>
</template>
