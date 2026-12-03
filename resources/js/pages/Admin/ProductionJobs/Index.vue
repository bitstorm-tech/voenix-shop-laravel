<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import { RefreshCw } from 'lucide-vue-next';
import AdminJobsTable from '@/components/admin/logistics/AdminJobsTable.vue';
import ReleaseSpodJobDialog from '@/components/admin/logistics/ReleaseSpodJobDialog.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import ShipJobDialog from '@/components/shared/ShipJobDialog.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminJob, JobStatus } from '@/types/production';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    jobs: AdminJob[];
    suppliers: { id: number; name: string }[];
    status: JobStatus;
    supplier_id: number | null;
}>();

/** The value the supplier filter carries while it filters nothing. The URL has no id then. */
const ALL_SUPPLIERS = 'all';

const isReloading = shallowRef(false);
const shipDialogOpen = shallowRef(false);
const jobToShip = shallowRef<AdminJob | null>(null);
const releaseDialogOpen = shallowRef(false);
const jobToRelease = shallowRef<AdminJob | null>(null);

const supplierFilter = computed({
    get: () => (props.supplier_id === null ? ALL_SUPPLIERS : String(props.supplier_id)),
    set: (value: string) => visit(props.status, value === ALL_SUPPLIERS ? null : Number(value)),
});

const emptyMessage = computed(() =>
    props.status === 'OPEN' ? 'No production job is waiting to be shipped.' : 'No production job has been shipped yet.',
);

function visit(status: JobStatus, supplierId: number | null) {
    router.get('/admin/production-jobs', supplierId === null ? { status } : { status, supplier_id: supplierId }, {
        preserveScroll: true,
    });
}

function selectStatus(status: string) {
    visit(status === 'SHIPPED' ? 'SHIPPED' : 'OPEN', props.supplier_id);
}

function reload() {
    router.reload({
        onStart: () => (isReloading.value = true),
        onFinish: () => (isReloading.value = false),
    });
}

function openShipDialog(job: AdminJob) {
    jobToShip.value = job;
    shipDialogOpen.value = true;
}

function openReleaseDialog(job: AdminJob) {
    jobToRelease.value = job;
    releaseDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Logistics" breakpoint="lg">
            <template #actions>
                <Button variant="outline" size="sm" :disabled="isReloading" @click="reload">
                    <RefreshCw :class="['size-4', isReloading && 'animate-spin']" />
                    Reload
                </Button>
            </template>
        </AdminPageHeader>

        <p class="text-sm text-muted-foreground">
            Every supplier's production jobs. Download a document, or report a shipment on a supplier's behalf — the
            customer is notified either way.
        </p>

        <div class="flex flex-wrap items-end justify-between gap-4">
            <Tabs :model-value="status" @update:model-value="selectStatus($event as string)">
                <TabsList>
                    <TabsTrigger value="OPEN">Open</TabsTrigger>
                    <TabsTrigger value="SHIPPED">Shipped</TabsTrigger>
                </TabsList>
            </Tabs>

            <div class="w-full space-y-2 sm:w-64">
                <Label for="logistics-supplier-filter">Supplier</Label>
                <Select v-model="supplierFilter">
                    <SelectTrigger id="logistics-supplier-filter">
                        <SelectValue placeholder="All suppliers" />
                    </SelectTrigger>
                    <SelectContent>
                        <SelectItem :value="ALL_SUPPLIERS">All suppliers</SelectItem>
                        <SelectItem v-for="supplier in suppliers" :key="supplier.id" :value="String(supplier.id)">
                            {{ supplier.name }}
                        </SelectItem>
                    </SelectContent>
                </Select>
            </div>
        </div>

        <Card v-if="jobs.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            {{ emptyMessage }}
        </Card>

        <AdminJobsTable v-else :jobs="jobs" @ship="openShipDialog" @release="openReleaseDialog" />

        <ShipJobDialog
            v-model:open="shipDialogOpen"
            :job="jobToShip"
            :supplier-name="jobToShip?.supplier.name ?? null"
        />

        <ReleaseSpodJobDialog v-model:open="releaseDialogOpen" :job="jobToRelease" />
    </section>
</template>
