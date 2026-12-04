<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import { RefreshCw } from 'lucide-vue-next';
import OperationsFindingsTable from '@/components/admin/operations/OperationsFindingsTable.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatAdminStamp } from '@/lib/adminStamp';
import type { OperationsFinding } from '@/types/operations';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    findings: OperationsFinding[];
    resolved: boolean;
    /** `null` before the first scan. */
    last_scan_at: string | null;
}>();

/** The scan runs every five minutes; three missed intervals mean scans fail or nothing runs them. */
const STALE_SCAN_MINUTES = 15;

const isReloading = shallowRef(false);

const emptyMessage = computed(() =>
    props.resolved ? 'No finding was resolved in the last seven days.' : 'Nothing is stuck: there is no open finding.',
);

/** How many whole minutes ago the last scan was, or `null` when it never happened. */
const lastScanMinutesAgo = computed(() => {
    if (props.last_scan_at === null) return null;
    const millis = Date.now() - new Date(props.last_scan_at).getTime();
    return Number.isNaN(millis) ? null : Math.max(0, Math.floor(millis / 60_000));
});

const lastScanText = computed(() => {
    if (props.last_scan_at === null) return 'Last scan: none yet.';
    const minutes = lastScanMinutesAgo.value;
    const ago = minutes === null ? '' : minutes === 0 ? ' (just now)' : ` (${String(minutes)} min ago)`;
    return `Last scan: ${formatAdminStamp(props.last_scan_at) ?? props.last_scan_at}${ago}`;
});

const lastScanIsStale = computed(
    () =>
        props.last_scan_at === null ||
        (lastScanMinutesAgo.value !== null && lastScanMinutesAgo.value >= STALE_SCAN_MINUTES),
);

function selectList(value: string) {
    router.get('/admin/operations', value === 'RESOLVED' ? { resolved: true } : {}, { preserveScroll: true });
}

function reload() {
    router.reload({
        onStart: () => (isReloading.value = true),
        onFinish: () => (isReloading.value = false),
    });
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Operations" breakpoint="lg">
            <template #actions>
                <Button variant="outline" size="sm" :disabled="isReloading" @click="reload">
                    <RefreshCw :class="['size-4', isReloading && 'animate-spin']" />
                    Reload
                </Button>
            </template>
        </AdminPageHeader>

        <p class="text-sm text-muted-foreground">
            Orders that stand still: payments, production, delivery, and shipping. The list is refreshed by a scan every
            five minutes; a finding resolves on its own once its row moves on.
        </p>

        <Alert v-if="lastScanIsStale" variant="warning">
            {{ lastScanText }} The operations scan should run every five minutes; check that the scheduler runs and the
            backend log for errors of the "operations" task.
        </Alert>
        <p v-else class="text-sm text-muted-foreground">{{ lastScanText }}</p>

        <Tabs :model-value="resolved ? 'RESOLVED' : 'OPEN'" @update:model-value="selectList($event as string)">
            <TabsList>
                <TabsTrigger value="OPEN">Open</TabsTrigger>
                <TabsTrigger value="RESOLVED">Resolved in the last 7 days</TabsTrigger>
            </TabsList>
        </Tabs>

        <Card v-if="findings.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            {{ emptyMessage }}
        </Card>

        <OperationsFindingsTable v-else :findings="findings" :resolved="resolved" />
    </section>
</template>
