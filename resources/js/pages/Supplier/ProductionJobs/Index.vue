<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import ShipJobDialog from '@/components/shared/ShipJobDialog.vue';
import SupplierJobCard from '@/components/supplier/SupplierJobCard.vue';
import { Card } from '@/components/ui/card';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import SupplierLayout from '@/layouts/SupplierLayout.vue';
import type { JobStatus, SupplierJob } from '@/types/production';

defineOptions({ layout: SupplierLayout });

const props = defineProps<{
    supplier_name: string;
    status: JobStatus;
    jobs: SupplierJob[];
}>();

const shipDialogOpen = shallowRef(false);
const jobToShip = shallowRef<SupplierJob | null>(null);

const emptyMessage = computed(() =>
    props.status === 'OPEN' ? 'There is nothing to pack right now.' : 'No job has been shipped yet.',
);

/** The tab is the URL: a reloaded or shared `?status=SHIPPED` shows the shipped list. */
function selectStatus(status: string) {
    if (status !== props.status) {
        router.get('/supplier/production-jobs', { status }, { preserveScroll: true });
    }
}

function openShipDialog(job: SupplierJob) {
    jobToShip.value = job;
    shipDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <div>
            <h1 class="text-xl font-semibold text-foreground">Production jobs</h1>
            <p class="text-sm text-muted-foreground">Print the document, pack the items, and report the shipment.</p>
        </div>

        <Tabs :model-value="status" @update:model-value="selectStatus($event as string)">
            <TabsList>
                <TabsTrigger value="OPEN">Open</TabsTrigger>
                <TabsTrigger value="SHIPPED">Shipped</TabsTrigger>
            </TabsList>
        </Tabs>

        <Card v-if="jobs.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            {{ emptyMessage }}
        </Card>

        <div v-else class="space-y-3">
            <SupplierJobCard v-for="job in jobs" :key="job.job_id" :job="job" @ship="openShipDialog(job)" />
        </div>

        <ShipJobDialog v-model:open="shipDialogOpen" :job="jobToShip" />
    </section>
</template>
