<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue';
import { router, useForm } from '@inertiajs/vue3';
import { Copy, KeyRound, Trash2 } from 'lucide-vue-next';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useToast } from '@/composables/useToast';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatAdminStamp } from '@/lib/adminStamp';

defineOptions({ layout: AdminLayout });

interface AccessToken {
    id: number;
    name: string;
    user_email: string;
    created_at: string;
    last_used_at: string | null;
}

const props = defineProps<{
    tokens: AccessToken[];
    /** The token just created, present only in the answer to the create. */
    created: { name: string; token: string } | null;
}>();

const { toast } = useToast();
const form = useForm({ name: '' });
/** Component state only, so leaving or reloading the page drops the token for good. */
const createdToken = shallowRef<string | null>(null);
const pending = ref<AccessToken | null>(null);
const isRevoking = shallowRef(false);

watch(
    () => props.created,
    (created) => {
        if (created) createdToken.value = created.token;
    },
    { immediate: true },
);

const endpointUrl = `${window.location.origin}/api/mcp`;
const command = computed(
    () =>
        `claude mcp add --transport http voenix-admin ${endpointUrl} --header "Authorization: Bearer ${createdToken.value ?? ''}"`,
);

const confirmOpen = computed({
    get: () => pending.value !== null,
    set: (open: boolean) => {
        if (!open && !isRevoking.value) pending.value = null;
    },
});

function create() {
    form.post('/admin/access-tokens', {
        preserveScroll: true,
        onSuccess: () => form.reset(),
    });
}

async function copy(value: string, what: string) {
    try {
        await navigator.clipboard.writeText(value);
        toast({ title: `${what} copied`, variant: 'success' });
    } catch {
        toast({
            title: 'Copy failed',
            description: `The ${what.toLowerCase()} could not be copied to the clipboard.`,
            variant: 'destructive',
        });
    }
}

function confirmRevoke() {
    if (pending.value === null) return;
    router.delete(`/admin/access-tokens/${String(pending.value.id)}`, {
        preserveScroll: true,
        onStart: () => (isRevoking.value = true),
        onFinish: () => {
            isRevoking.value = false;
            pending.value = null;
        },
    });
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Access tokens" breakpoint="lg" />

        <p class="text-sm text-muted-foreground">
            An access token lets an AI client such as Claude Code administer the catalog and master data through the MCP
            endpoint, acting as the admin who created it. It never reaches orders, production, logins, or these tokens.
            A token has no expiry; revoke it when it is no longer needed.
        </p>

        <Card class="p-4">
            <form class="flex flex-wrap items-start gap-3" @submit.prevent="create">
                <FormField label="Name" for="access-token-name" :error="form.errors.name" class="min-w-64 flex-1">
                    <Input
                        id="access-token-name"
                        v-model="form.name"
                        type="text"
                        placeholder="e.g. Claude Code on my laptop"
                        :maxlength="100"
                        :aria-invalid="form.errors.name ? true : undefined"
                    />
                </FormField>
                <Button type="submit" class="mt-6" :disabled="form.processing">
                    <KeyRound class="size-4" />
                    Create token
                </Button>
            </form>
        </Card>

        <Card v-if="createdToken" class="space-y-3 p-4">
            <p class="font-medium">
                Copy the token now. It cannot be shown again; leaving or reloading this page drops it.
            </p>
            <div class="space-y-1">
                <p class="text-sm text-muted-foreground">Token</p>
                <div class="flex items-center gap-2">
                    <code class="min-w-0 flex-1 rounded bg-muted px-2 py-1 text-sm break-all">{{ createdToken }}</code>
                    <Button variant="outline" size="sm" @click="copy(createdToken, 'Token')">
                        <Copy class="size-4" />
                        Copy
                    </Button>
                </div>
            </div>
            <div class="space-y-1">
                <p class="text-sm text-muted-foreground">Endpoint URL</p>
                <code class="block rounded bg-muted px-2 py-1 text-sm break-all">{{ endpointUrl }}</code>
            </div>
            <div class="space-y-1">
                <p class="text-sm text-muted-foreground">Claude Code</p>
                <div class="flex items-center gap-2">
                    <code class="min-w-0 flex-1 rounded bg-muted px-2 py-1 text-sm break-all">{{ command }}</code>
                    <Button variant="outline" size="sm" @click="copy(command, 'Command')">
                        <Copy class="size-4" />
                        Copy
                    </Button>
                </div>
            </div>
            <Button variant="outline" size="sm" @click="createdToken = null">Done</Button>
        </Card>

        <Card v-if="tokens.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            There is no access token.
        </Card>

        <Card v-else class="overflow-hidden">
            <div class="overflow-x-auto">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>Name</TableHead>
                            <TableHead>Owner</TableHead>
                            <TableHead>Created</TableHead>
                            <TableHead>Last used</TableHead>
                            <TableHead class="text-right">Actions</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow v-for="token in tokens" :key="token.id">
                            <TableCell class="font-medium">{{ token.name }}</TableCell>
                            <TableCell class="text-muted-foreground">{{ token.user_email }}</TableCell>
                            <TableCell class="whitespace-nowrap text-muted-foreground">
                                {{ formatAdminStamp(token.created_at) }}
                            </TableCell>
                            <TableCell class="whitespace-nowrap text-muted-foreground">
                                {{ formatAdminStamp(token.last_used_at) ?? 'never' }}
                            </TableCell>
                            <TableCell class="text-right">
                                <Button variant="outline" size="sm" @click="pending = token">
                                    <Trash2 class="size-4" />
                                    Revoke
                                </Button>
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>
            </div>
        </Card>

        <ConfirmDeleteDialog
            v-model:open="confirmOpen"
            :title="`Revoke ${pending?.name ?? 'this token'}?`"
            description="A client that uses this token loses access at once. This cannot be undone."
            confirm-label="Revoke"
            :deleting="isRevoking"
            @confirm="confirmRevoke"
        />
    </section>
</template>
