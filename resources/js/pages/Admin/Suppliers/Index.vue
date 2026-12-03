<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { Plus } from 'lucide-vue-next';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import AdminSupplierDialog from '@/components/admin/suppliers/AdminSupplierDialog.vue';
import AdminSupplierLoginsDialog from '@/components/admin/suppliers/AdminSupplierLoginsDialog.vue';
import AdminSuppliersTable from '@/components/admin/suppliers/AdminSuppliersTable.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { Country } from '@/types/country';
import type { Supplier } from '@/types/supplier';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    suppliers: Supplier[];
    countries: Country[];
}>();

const isSupplierDialogOpen = shallowRef(false);
const selectedSupplier = shallowRef<Supplier | null>(null);

function open(supplier: Supplier | null) {
    selectedSupplier.value = supplier;
    isSupplierDialogOpen.value = true;
}

const isLoginsDialogOpen = shallowRef(false);
const supplierIdForLogins = shallowRef<number | null>(null);
// Read from the props, so the list follows each login created or deleted while the dialog is open.
const supplierForLogins = computed(
    () => props.suppliers.find((supplier) => supplier.id === supplierIdForLogins.value) ?? null,
);

function openLogins(supplier: Supplier) {
    supplierIdForLogins.value = supplier.id;
    isLoginsDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Suppliers" breakpoint="lg">
            <template #actions>
                <Button size="sm" @click="open(null)">
                    <Plus class="size-4" />
                    Add Supplier
                </Button>
            </template>
        </AdminPageHeader>

        <Card v-if="suppliers.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No suppliers found.
        </Card>

        <AdminSuppliersTable v-else :suppliers="suppliers" @edit="open" @manage-logins="openLogins" />

        <AdminSupplierDialog v-model:open="isSupplierDialogOpen" :supplier="selectedSupplier" :countries="countries" />

        <AdminSupplierLoginsDialog v-model:open="isLoginsDialogOpen" :supplier="supplierForLogins" />
    </section>
</template>
