<script setup lang="ts">
import { shallowRef } from 'vue';
import { Plus } from 'lucide-vue-next';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import AdminVatDialog from '@/components/admin/vat/AdminVatDialog.vue';
import AdminVatTable from '@/components/admin/vat/AdminVatTable.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { Vat } from '@/types/vat';

defineOptions({ layout: AdminLayout });

defineProps<{
    vats: Vat[];
}>();

const isVatDialogOpen = shallowRef(false);
const selectedVat = shallowRef<Vat | null>(null);

function open(vat: Vat | null) {
    selectedVat.value = vat;
    isVatDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="VAT" breakpoint="lg">
            <template #actions>
                <Button size="sm" @click="open(null)">
                    <Plus class="size-4" />
                    New VAT
                </Button>
            </template>
        </AdminPageHeader>

        <Card v-if="vats.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No VAT entries found.
        </Card>

        <AdminVatTable v-else :vats="vats" @edit="open" />

        <AdminVatDialog v-model:open="isVatDialogOpen" :vat="selectedVat" />
    </section>
</template>
