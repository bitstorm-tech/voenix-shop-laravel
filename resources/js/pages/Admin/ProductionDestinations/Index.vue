<script setup lang="ts">
import { shallowRef } from 'vue';
import { Pencil, Plus } from 'lucide-vue-next';
import AdminProductionDestinationDialog from '@/components/admin/logistics/AdminProductionDestinationDialog.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { ProductionDestination } from '@/types/productionDestination';
import type { Supplier } from '@/types/supplier';

defineOptions({ layout: AdminLayout });

defineProps<{
    destinations: ProductionDestination[];
    suppliers: Supplier[];
}>();

const isDialogOpen = shallowRef(false);
const selectedDestination = shallowRef<ProductionDestination | null>(null);

function open(destination: ProductionDestination | null) {
    selectedDestination.value = destination;
    isDialogOpen.value = true;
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
                        <TableRow
                            v-for="destination in destinations"
                            :key="destination.id"
                            :data-testid="`destination-row-${destination.id}`"
                        >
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
                            <TableCell class="min-w-48 text-muted-foreground">{{ accountNote(destination) }}</TableCell>
                            <TableCell class="min-w-40 text-muted-foreground">
                                {{ destination.notification_email ?? '—' }}
                            </TableCell>
                            <TableCell class="whitespace-nowrap">
                                <Badge :variant="destination.enabled ? 'success' : 'muted'">
                                    {{ destination.enabled ? 'Enabled' : 'Disabled' }}
                                </Badge>
                            </TableCell>
                            <TableCell class="whitespace-nowrap text-right">
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="icon-sm"
                                    :aria-label="`Edit destination ${destination.label}`"
                                    @click="open(destination)"
                                >
                                    <Pencil class="size-4" />
                                </Button>
                            </TableCell>
                        </TableRow>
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
