<script setup lang="ts">
import { shallowRef } from 'vue';
import { Plus } from 'lucide-vue-next';
import AdminCountriesTable from '@/components/admin/countries/AdminCountriesTable.vue';
import AdminCountryDialog from '@/components/admin/countries/AdminCountryDialog.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { Country } from '@/types/country';

defineOptions({ layout: AdminLayout });

defineProps<{
    countries: Country[];
}>();

const isCountryDialogOpen = shallowRef(false);
const selectedCountry = shallowRef<Country | null>(null);

function open(country: Country | null) {
    selectedCountry.value = country;
    isCountryDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Countries" breakpoint="lg">
            <template #actions>
                <Button size="sm" @click="open(null)">
                    <Plus class="size-4" />
                    New Country
                </Button>
            </template>
        </AdminPageHeader>

        <Card v-if="countries.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No shipping countries configured.
        </Card>

        <AdminCountriesTable v-else :countries="countries" @edit="open" />

        <AdminCountryDialog v-model:open="isCountryDialogOpen" :country="selectedCountry" />
    </section>
</template>
