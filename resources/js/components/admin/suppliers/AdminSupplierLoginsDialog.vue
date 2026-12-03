<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import { computed, shallowRef, watch } from 'vue';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import type { Supplier, SupplierLogin } from '@/types/supplier';

const props = defineProps<{
    supplier: Supplier | null;
}>();

const open = defineModel<boolean>('open', { required: true });

const form = useForm({ email: '' });
const deletion = useForm({});
const loginToDelete = shallowRef<SupplierLogin | null>(null);
const isDeleteDialogOpen = shallowRef(false);

const logins = computed(() => props.supplier?.logins ?? []);

watch(open, () => {
    form.reset();
    form.clearErrors();
    loginToDelete.value = null;
    isDeleteDialogOpen.value = false;
});

function createLogin() {
    if (props.supplier === null) {
        return;
    }

    form.post(`/admin/suppliers/${props.supplier.id}/logins`, {
        preserveScroll: true,
        preserveState: true,
        onSuccess: () => form.reset(),
    });
}

function askToDelete(login: SupplierLogin) {
    loginToDelete.value = login;
    isDeleteDialogOpen.value = true;
}

function deleteLogin() {
    const login = loginToDelete.value;
    if (login === null) {
        return;
    }

    deletion.delete(`/admin/supplier-logins/${login.id}`, {
        preserveScroll: true,
        preserveState: true,
        onFinish: () => {
            isDeleteDialogOpen.value = false;
            loginToDelete.value = null;
        },
    });
}

/** The creation timestamp is an ISO instant; the date is all an operator needs. */
function createdDate(login: SupplierLogin): string {
    return login.created_at.slice(0, 10);
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="w-[calc(100%-2rem)] max-w-2xl rounded-xl" @interact-outside.prevent>
            <DialogHeader>
                <DialogTitle>Logins for {{ supplier?.name ?? 'this supplier' }}</DialogTitle>
                <DialogDescription>
                    Everybody listed here can sign in to the supplier portal and see this supplier's production jobs. A
                    new login receives an invitation e-mail with a link to set its password; an address that already has
                    a confirmed account is linked and keeps its password.
                </DialogDescription>
            </DialogHeader>

            <div class="space-y-5">
                <p v-if="logins.length === 0" class="text-sm text-muted-foreground">This supplier has no login yet.</p>

                <Table v-else>
                    <TableHeader>
                        <TableRow>
                            <TableHead>Email</TableHead>
                            <TableHead>Created</TableHead>
                            <TableHead class="text-right">Actions</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <TableRow v-for="login in logins" :key="login.id">
                            <TableCell class="min-w-48 text-foreground">{{ login.email }}</TableCell>
                            <TableCell class="whitespace-nowrap text-muted-foreground">
                                {{ createdDate(login) }}
                            </TableCell>
                            <TableCell class="whitespace-nowrap text-right">
                                <Button
                                    variant="outline"
                                    size="icon-sm"
                                    :aria-label="`Delete login ${login.email}`"
                                    :title="`Delete login ${login.email}`"
                                    :disabled="deletion.processing"
                                    @click="askToDelete(login)"
                                >
                                    <Trash2 class="size-4" />
                                    <span class="sr-only">Delete</span>
                                </Button>
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>

                <form class="space-y-2 border-t border-border pt-5" @submit.prevent="createLogin">
                    <Label for="supplier-login-email">Email</Label>
                    <div class="flex flex-wrap items-start gap-2">
                        <Input
                            id="supplier-login-email"
                            v-model="form.email"
                            type="email"
                            required
                            autocomplete="off"
                            placeholder="name@example.com"
                            class="min-w-48 flex-1"
                            :disabled="form.processing"
                            :aria-invalid="form.errors.email ? true : undefined"
                        />
                        <Button type="submit" :disabled="form.processing">
                            {{ form.processing ? 'Creating...' : 'Create login' }}
                        </Button>
                    </div>
                    <p v-if="form.errors.email" class="text-sm text-destructive">{{ form.errors.email }}</p>
                    <p v-else class="text-sm text-muted-foreground">
                        The address is the user name of the login. An existing account with it is linked.
                    </p>
                </form>
            </div>

            <ConfirmDeleteDialog
                v-model:open="isDeleteDialogOpen"
                title="Delete login?"
                :description="`This revokes the supplier access of ${loginToDelete?.email ?? ''} immediately. A login that is only a supplier login is deleted permanently; an account that is also a customer account keeps that.`"
                confirm-label="Delete login"
                :deleting="deletion.processing"
                confirm-test-id="confirm-delete-supplier-login"
                @confirm="deleteLogin"
            />

            <DialogFooter>
                <Button type="button" variant="outline" @click="open = false">Close</Button>
            </DialogFooter>
        </DialogContent>
    </Dialog>
</template>
