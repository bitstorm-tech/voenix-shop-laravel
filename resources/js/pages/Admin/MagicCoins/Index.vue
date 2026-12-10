<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router, useForm } from '@inertiajs/vue3';
import { Ban, Check, Coins, RefreshCw, ShieldOff, X } from 'lucide-vue-next';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatAdminStamp } from '@/lib/adminStamp';
import type { MagicCoinRequest, MagicCoinRequestBlock } from '@/types/magicCoins';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    pending_requests: MagicCoinRequest[];
    decided_requests: MagicCoinRequest[];
    blocks: MagicCoinRequestBlock[];
}>();

const DEFAULT_GRANT_AMOUNT = 10;
const AMOUNT_HINT = 'Enter a whole number between 1 and 1000.';

type ActiveTab = 'PENDING' | 'DECIDED' | 'BLOCKED';
const activeTab = shallowRef<ActiveTab>('PENDING');
const isReloading = shallowRef(false);

const requests = computed(() => (activeTab.value === 'PENDING' ? props.pending_requests : props.decided_requests));

// The amounts hold their text as typed; each submit converts it to what the server takes.
const grant = useForm({ email: '', amount: String(DEFAULT_GRANT_AMOUNT) });
const approval = useForm({ amount: String(DEFAULT_GRANT_AMOUNT) });
// A request decided in the meantime is refused under `request`.
const rejection = useForm<{ block_user: boolean; request?: string }>({ block_user: false });
const approvalError = computed(() => (approval.errors as Record<string, string | undefined>).request);

const approveTarget = shallowRef<MagicCoinRequest | null>(null);
const rejectTarget = shallowRef<MagicCoinRequest | null>(null);
const unblockingId = shallowRef<number | null>(null);
const unblockError = shallowRef<string | null>(null);

const approveDialogOpen = computed({
    get: () => approveTarget.value !== null,
    set: (open: boolean) => {
        if (!open && !approval.processing) {
            approveTarget.value = null;
        }
    },
});

const rejectDialogOpen = computed({
    get: () => rejectTarget.value !== null,
    set: (open: boolean) => {
        if (!open && !rejection.processing) {
            rejectTarget.value = null;
        }
    },
});

function parsePositiveInteger(value: string | number): number | null {
    const trimmed = String(value).trim();
    if (!/^\d+$/.test(trimmed)) return null;
    const parsed = Number(trimmed);
    return Number.isSafeInteger(parsed) && parsed >= 1 && parsed <= 1000 ? parsed : null;
}

function formatConsumptionSpan(startIso: string | null, endIso: string | null): string {
    if (!startIso || !endIso) return '—';
    const start = new Date(startIso).getTime();
    const end = new Date(endIso).getTime();
    if (Number.isNaN(start) || Number.isNaN(end)) return '—';
    const seconds = Math.max(0, Math.round((end - start) / 1000));
    if (seconds < 60) return `${seconds}s`;
    const minutes = Math.round(seconds / 60);
    if (minutes < 60) return `${minutes} min`;
    const hours = Math.round(minutes / 60);
    if (hours < 48) return `${hours} h`;
    const days = Math.round(hours / 24);
    return `${days} d`;
}

function reload() {
    router.reload({
        onStart: () => (isReloading.value = true),
        onFinish: () => (isReloading.value = false),
    });
}

function selectTab(value: string) {
    activeTab.value = value === 'DECIDED' || value === 'BLOCKED' ? value : 'PENDING';
    unblockError.value = null;
}

function openApprove(request: MagicCoinRequest) {
    approveTarget.value = request;
    approval.defaults({ amount: String(DEFAULT_GRANT_AMOUNT) });
    approval.reset();
    approval.clearErrors();
}

function confirmApprove() {
    const target = approveTarget.value;
    if (target === null) return;
    approval.clearErrors();

    const amount = parsePositiveInteger(approval.amount);
    if (amount === null) {
        approval.setError('amount', AMOUNT_HINT);
        return;
    }

    approval
        .transform(() => ({ amount }))
        .post(`/admin/magic-coin-requests/${target.id}/approval`, {
            preserveScroll: true,
            onSuccess: () => (approveTarget.value = null),
        });
}

function openReject(request: MagicCoinRequest) {
    rejectTarget.value = request;
    rejection.clearErrors();
}

function confirmReject(blockUser: boolean) {
    const target = rejectTarget.value;
    if (target === null) return;

    rejection.block_user = blockUser;
    rejection.post(`/admin/magic-coin-requests/${target.id}/rejection`, {
        preserveScroll: true,
        onSuccess: () => (rejectTarget.value = null),
    });
}

function submitManualGrant() {
    grant.clearErrors();

    if (!grant.email.trim()) {
        grant.setError('email', 'Email is required.');
        return;
    }
    const amount = parsePositiveInteger(grant.amount);
    if (amount === null) {
        grant.setError('amount', AMOUNT_HINT);
        return;
    }

    grant
        .transform((data) => ({ email: data.email.trim(), amount }))
        .post('/admin/magic-coin-grants', {
            preserveScroll: true,
            onSuccess: () => grant.reset(),
        });
}

function unblock(block: MagicCoinRequestBlock) {
    unblockError.value = null;
    router.delete(`/admin/magic-coin-request-blocks/${block.id}`, {
        preserveScroll: true,
        onStart: () => (unblockingId.value = block.id),
        onFinish: () => (unblockingId.value = null),
        onError: () => (unblockError.value = 'The account could not be unblocked.'),
    });
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Magic Coins" breakpoint="lg">
            <template #actions>
                <Button variant="outline" size="sm" :disabled="isReloading" @click="reload">
                    <RefreshCw :class="['size-4', isReloading && 'animate-spin']" />
                    Reload
                </Button>
            </template>
        </AdminPageHeader>

        <p class="text-sm text-muted-foreground">
            Review refill requests from signed-in customers who ran out of Magic Coins. Approving a request or granting
            coins manually sends the customer a notification email without naming the exact coin count; rejecting sends
            no email.
        </p>

        <Card class="p-4">
            <form class="flex flex-wrap items-start gap-3" @submit.prevent="submitManualGrant">
                <FormField
                    label="Grant coins directly (customer email)"
                    for="manual-grant-email"
                    :error="grant.errors.email"
                    class="min-w-64 flex-1"
                >
                    <Input
                        id="manual-grant-email"
                        v-model="grant.email"
                        type="email"
                        placeholder="customer@example.com"
                        :aria-invalid="grant.errors.email ? true : undefined"
                    />
                </FormField>
                <FormField label="Coins" for="manual-grant-amount" :error="grant.errors.amount" class="w-32">
                    <Input
                        id="manual-grant-amount"
                        v-model="grant.amount"
                        type="number"
                        min="1"
                        max="1000"
                        :aria-invalid="grant.errors.amount ? true : undefined"
                    />
                </FormField>
                <Button type="submit" class="mt-6" :disabled="grant.processing" data-testid="manual-grant-submit">
                    <Coins class="size-4" />
                    Grant Magic Coins
                </Button>
            </form>
        </Card>

        <Tabs :model-value="activeTab" @update:model-value="selectTab($event as string)">
            <TabsList>
                <TabsTrigger value="PENDING">Pending</TabsTrigger>
                <TabsTrigger value="DECIDED">History</TabsTrigger>
                <TabsTrigger value="BLOCKED">Blocked accounts</TabsTrigger>
            </TabsList>
        </Tabs>

        <Alert v-if="unblockError" variant="destructive">{{ unblockError }}</Alert>

        <!-- Blocked accounts table -->
        <template v-if="activeTab === 'BLOCKED'">
            <Card v-if="blocks.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
                No accounts are currently blocked from requesting Magic Coins.
            </Card>

            <Card v-else class="overflow-hidden">
                <div class="overflow-x-auto">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead>Account</TableHead>
                                <TableHead>Paid orders</TableHead>
                                <TableHead>Balance</TableHead>
                                <TableHead>Blocked</TableHead>
                                <TableHead class="text-right">Actions</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            <TableRow v-for="block in blocks" :key="block.id" data-testid="blocked-account-row">
                                <TableCell>
                                    <div class="font-medium">{{ block.user_email }}</div>
                                    <div v-if="block.user_name" class="text-xs text-muted-foreground">
                                        {{ block.user_name }}
                                    </div>
                                    <div class="text-xs text-muted-foreground">
                                        Joined {{ formatAdminStamp(block.account_created_at) }}
                                    </div>
                                </TableCell>
                                <TableCell class="tabular-nums">{{ block.paid_order_count }}</TableCell>
                                <TableCell class="tabular-nums">{{ block.current_balance }}</TableCell>
                                <TableCell class="text-sm text-muted-foreground">
                                    <div>{{ formatAdminStamp(block.blocked_at) }}</div>
                                    <div v-if="block.blocked_by_email" class="text-xs">
                                        by {{ block.blocked_by_email }}
                                    </div>
                                </TableCell>
                                <TableCell class="text-right">
                                    <Button
                                        variant="outline"
                                        size="sm"
                                        :disabled="unblockingId === block.id"
                                        :data-testid="`unblock-${block.user_id}`"
                                        @click="unblock(block)"
                                    >
                                        <ShieldOff class="size-4" />
                                        Unblock
                                    </Button>
                                </TableCell>
                            </TableRow>
                        </TableBody>
                    </Table>
                </div>
            </Card>
        </template>

        <!-- Pending & History requests table -->
        <template v-else>
            <Card v-if="requests.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
                {{
                    activeTab === 'PENDING'
                        ? 'There are no pending Magic Coin requests.'
                        : 'No Magic Coin requests have been decided yet.'
                }}
            </Card>

            <Card v-else class="overflow-hidden">
                <div class="overflow-x-auto">
                    <Table>
                        <TableHeader>
                            <TableRow>
                                <TableHead>Account</TableHead>
                                <TableHead>Shop activity</TableHead>
                                <TableHead>Coin usage</TableHead>
                                <TableHead>Requested</TableHead>
                                <TableHead v-if="activeTab === 'DECIDED'">Decision</TableHead>
                                <TableHead v-if="activeTab === 'PENDING'" class="text-right">Actions</TableHead>
                            </TableRow>
                        </TableHeader>
                        <TableBody>
                            <TableRow
                                v-for="request in requests"
                                :key="request.id"
                                data-testid="magic-coin-request-row"
                            >
                                <TableCell>
                                    <div class="font-medium">{{ request.user_email }}</div>
                                    <div v-if="request.user_name" class="text-xs text-muted-foreground">
                                        {{ request.user_name }}
                                    </div>
                                    <div class="text-xs text-muted-foreground">
                                        Joined {{ formatAdminStamp(request.account_created_at) }}
                                    </div>
                                </TableCell>
                                <TableCell class="text-sm">
                                    <div class="flex flex-wrap gap-1.5">
                                        <Badge :variant="request.paid_order_count > 0 ? 'success' : 'muted'">
                                            {{ request.paid_order_count }} paid
                                            {{ request.paid_order_count === 1 ? 'order' : 'orders' }}
                                        </Badge>
                                        <Badge :variant="request.active_cart_item_count > 0 ? 'warning' : 'muted'">
                                            {{ request.active_cart_item_count }} in cart
                                        </Badge>
                                    </div>
                                </TableCell>
                                <TableCell class="text-sm text-muted-foreground">
                                    <div class="text-foreground tabular-nums">
                                        Balance: {{ request.current_balance }}
                                    </div>
                                    <div class="text-xs">
                                        {{ request.total_request_count }}
                                        {{ request.total_request_count === 1 ? 'request' : 'requests' }} ·
                                        {{ request.total_approved_coins }} coins granted
                                    </div>
                                    <div class="text-xs">
                                        Spend span:
                                        {{
                                            formatConsumptionSpan(
                                                request.coins_first_spent_at,
                                                request.coins_last_updated_at,
                                            )
                                        }}
                                    </div>
                                </TableCell>
                                <TableCell class="text-sm whitespace-nowrap text-muted-foreground">
                                    {{ formatAdminStamp(request.created_at) }}
                                </TableCell>
                                <TableCell v-if="activeTab === 'DECIDED'" class="text-sm">
                                    <div class="flex flex-wrap items-center gap-1.5">
                                        <Badge v-if="request.status === 'APPROVED'" variant="success">
                                            Approved (+{{ request.granted_coins }})
                                        </Badge>
                                        <Badge v-else-if="request.blocked_user" variant="warning">
                                            Rejected &amp; blocked
                                        </Badge>
                                        <Badge v-else variant="muted">Rejected</Badge>
                                    </div>
                                    <div v-if="request.decided_at" class="mt-1 text-xs text-muted-foreground">
                                        {{ formatAdminStamp(request.decided_at) }}
                                        <span v-if="request.decided_by_email">· {{ request.decided_by_email }}</span>
                                    </div>
                                </TableCell>
                                <TableCell v-if="activeTab === 'PENDING'" class="text-right">
                                    <div class="flex justify-end gap-2">
                                        <Button
                                            size="sm"
                                            :data-testid="`approve-${request.id}`"
                                            @click="openApprove(request)"
                                        >
                                            <Check class="size-4" />
                                            Approve
                                        </Button>
                                        <Button
                                            variant="outline"
                                            size="sm"
                                            :data-testid="`reject-${request.id}`"
                                            @click="openReject(request)"
                                        >
                                            <X class="size-4" />
                                            Reject
                                        </Button>
                                    </div>
                                </TableCell>
                            </TableRow>
                        </TableBody>
                    </Table>
                </div>
            </Card>
        </template>

        <!-- Approve dialog -->
        <Dialog v-model:open="approveDialogOpen">
            <DialogContent class="sm:max-w-md" data-testid="approve-request-dialog">
                <DialogHeader>
                    <DialogTitle>Approve Magic Coins request</DialogTitle>
                    <DialogDescription>
                        Credit new Magic Coins to {{ approveTarget?.user_email }}. The customer will receive a
                        notification email without the exact coin count.
                    </DialogDescription>
                </DialogHeader>

                <form class="space-y-4" @submit.prevent="confirmApprove">
                    <FormField label="Magic Coins to grant" for="approve-coin-amount" :error="approval.errors.amount">
                        <Input
                            id="approve-coin-amount"
                            v-model="approval.amount"
                            type="number"
                            min="1"
                            max="1000"
                            :aria-invalid="approval.errors.amount ? true : undefined"
                        />
                    </FormField>

                    <Alert v-if="approvalError" variant="destructive">{{ approvalError }}</Alert>

                    <DialogFooter>
                        <Button
                            type="button"
                            variant="outline"
                            :disabled="approval.processing"
                            @click="approveDialogOpen = false"
                        >
                            Cancel
                        </Button>
                        <Button type="submit" :disabled="approval.processing" data-testid="confirm-approve-button">
                            <Check class="size-4" />
                            Grant coins
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>

        <!-- Reject dialog -->
        <Dialog v-model:open="rejectDialogOpen">
            <DialogContent class="sm:max-w-md" data-testid="reject-request-dialog">
                <DialogHeader>
                    <DialogTitle>Reject Magic Coins request</DialogTitle>
                    <DialogDescription>
                        Decide how to reject the request from {{ rejectTarget?.user_email }}. No email is sent to the
                        customer.
                    </DialogDescription>
                </DialogHeader>

                <Alert v-if="rejection.errors.request" variant="destructive">{{ rejection.errors.request }}</Alert>

                <DialogFooter class="flex-col gap-2 sm:flex-row sm:justify-end">
                    <Button
                        type="button"
                        variant="outline"
                        :disabled="rejection.processing"
                        @click="rejectDialogOpen = false"
                    >
                        Cancel
                    </Button>
                    <Button
                        type="button"
                        variant="secondary"
                        :disabled="rejection.processing"
                        data-testid="confirm-soft-reject-button"
                        @click="confirmReject(false)"
                    >
                        <X class="size-4" />
                        Reject
                    </Button>
                    <Button
                        type="button"
                        variant="destructive"
                        :disabled="rejection.processing"
                        data-testid="confirm-block-reject-button"
                        @click="confirmReject(true)"
                    >
                        <Ban class="size-4" />
                        Reject &amp; block
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    </section>
</template>
