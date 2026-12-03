<script setup lang="ts">
import { computed, shallowRef, watchEffect } from 'vue';
import { Deferred, router, usePoll } from '@inertiajs/vue3';
import { Pencil, Plus, RefreshCw } from 'lucide-vue-next';
import AdminProductionDestinationDialog from '@/components/admin/logistics/AdminProductionDestinationDialog.vue';
import AdminSpodSyncPanel from '@/components/admin/logistics/AdminSpodSyncPanel.vue';
import AdminSpodWebhooks from '@/components/admin/logistics/AdminSpodWebhooks.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { SpodWebhookReport } from '@/types/production';
import type { ProductionDestination, SpodSyncState } from '@/types/productionDestination';
import type { Supplier } from '@/types/supplier';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    destinations: ProductionDestination[];
    suppliers: Supplier[];
    /** Keyed by the id of each SPOD destination. */
    spod_syncs: Record<number, SpodSyncState>;
    /** The partner's webhook subscriptions per SPOD destination; asked after the page renders. */
    spod_webhooks?: Record<number, SpodWebhookReport>;
}>();

const isDialogOpen = shallowRef(false);
const selectedDestination = shallowRef<ProductionDestination | null>(null);

function open(destination: ProductionDestination | null) {
    selectedDestination.value = destination;
    isDialogOpen.value = true;
}

const isAnySyncRunning = computed(() => Object.values(props.spod_syncs).some((state) => state.progress !== null));

// A sync runs as a queued job and outlives the page, so the page asks for its state while one runs.
const poll = usePoll(2000, { only: ['spod_syncs'] }, { autoStart: false });
watchEffect(() => (isAnySyncRunning.value ? poll.start() : poll.stop()));

function sync(destination: ProductionDestination) {
    router.post(`/admin/production-destinations/${destination.id}/spod-catalog-sync`, {}, { preserveScroll: true });
}

/** The account the channel talks to, in one line: an SFTP target, or the SPOD installation. */
function accountNote(destination: ProductionDestination): string {
    if (destination.channel === 'SFTP') {
        const { username, host, port, remote_path } = destination;
        return `${username}@${host}:${port}${remote_path}`;
    }

    return `${destination.environment} · ${destination.timeout_seconds}s`;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Production Destinations" breakpoint="lg">
            <template #actions>
                <Button size="sm" @click="open(null)">
                    <Plus class="size-4" />
                    Add Destination
                </Button>
            </template>
        </AdminPageHeader>

        <p class="text-sm text-muted-foreground">
            Where a supplier's production jobs go: an SFTP upload, or the print-on-demand partner's API. A supplier may
            have at most one enabled SPOD destination. Credentials are stored write-only and are never shown again.
        </p>

        <Card v-if="destinations.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No production destinations found.
        </Card>

        <Card v-else class="overflow-hidden">
            <div class="overflow-x-auto">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>Label</TableHead>
                            <TableHead>Supplier</TableHead>
                            <TableHead>Channel</TableHead>
                            <TableHead>Account</TableHead>
                            <TableHead>Notification</TableHead>
                            <TableHead>Status</TableHead>
                            <TableHead class="text-right">Actions</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <template v-for="destination in destinations" :key="destination.id">
                            <TableRow :data-testid="`destination-row-${destination.id}`">
                                <TableCell class="min-w-40 font-medium text-foreground">
                                    {{ destination.label }}
                                </TableCell>
                                <TableCell class="min-w-32 text-muted-foreground">{{
                                    destination.supplier.name
                                }}</TableCell>
                                <TableCell class="whitespace-nowrap">
                                    <Badge :variant="destination.channel === 'SPOD' ? 'success' : 'muted'">
                                        {{ destination.channel }}
                                    </Badge>
                                </TableCell>
                                <TableCell class="min-w-48 text-muted-foreground">{{
                                    accountNote(destination)
                                }}</TableCell>
                                <TableCell class="min-w-40 text-muted-foreground">
                                    {{ destination.notification_email ?? '—' }}
                                </TableCell>
                                <TableCell class="whitespace-nowrap">
                                    <Badge :variant="destination.enabled ? 'success' : 'muted'">
                                        {{ destination.enabled ? 'Enabled' : 'Disabled' }}
                                    </Badge>
                                </TableCell>
                                <TableCell class="whitespace-nowrap text-right">
                                    <div class="flex items-center justify-end gap-2">
                                        <!-- A disabled destination still syncs: its catalog is read, its jobs are not sent. -->
                                        <Button
                                            v-if="destination.channel === 'SPOD'"
                                            type="button"
                                            variant="outline"
                                            size="sm"
                                            :disabled="spod_syncs[destination.id]?.progress != null"
                                            :data-testid="`destination-sync-${destination.id}`"
                                            @click="sync(destination)"
                                        >
                                            <RefreshCw
                                                :class="[
                                                    'size-4',
                                                    spod_syncs[destination.id]?.progress && 'animate-spin',
                                                ]"
                                            />
                                            {{
                                                spod_syncs[destination.id]?.progress
                                                    ? 'Syncing...'
                                                    : 'Sync from Spreadconnect'
                                            }}
                                        </Button>
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="icon-sm"
                                            :aria-label="`Edit destination ${destination.label}`"
                                            @click="open(destination)"
                                        >
                                            <Pencil class="size-4" />
                                        </Button>
                                    </div>
                                </TableCell>
                            </TableRow>
                            <TableRow v-if="destination.channel === 'SPOD'">
                                <TableCell colspan="7" class="py-2">
                                    <Deferred data="spod_webhooks">
                                        <template #fallback>
                                            <AdminSpodWebhooks :destination-id="destination.id" :report="undefined" />
                                        </template>
                                        <AdminSpodWebhooks
                                            :destination-id="destination.id"
                                            :report="spod_webhooks?.[destination.id]"
                                        />
                                    </Deferred>
                                </TableCell>
                            </TableRow>
                            <TableRow v-if="spod_syncs[destination.id]?.progress || spod_syncs[destination.id]?.report">
                                <TableCell colspan="7" class="bg-muted/30">
                                    <AdminSpodSyncPanel
                                        :destination-id="destination.id"
                                        :environment="destination.environment"
                                        :state="spod_syncs[destination.id]!"
                                    />
                                </TableCell>
                            </TableRow>
                        </template>
                    </TableBody>
                </Table>
            </div>
        </Card>

        <AdminProductionDestinationDialog
            v-model:open="isDialogOpen"
            :destination="selectedDestination"
            :suppliers="suppliers"
        />
    </section>
</template>
