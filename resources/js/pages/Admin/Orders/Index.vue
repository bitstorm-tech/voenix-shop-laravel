<script setup lang="ts">
import { shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import { Search } from 'lucide-vue-next';
import AdminOrdersTable from '@/components/admin/orders/AdminOrdersTable.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { AdminOrderRow } from '@/types/order';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    orders: AdminOrderRow[];
    email: string | null;
}>();

const emailInput = shallowRef(props.email ?? '');
const isLoading = shallowRef(false);

function filterOrders() {
    const email = emailInput.value.trim();
    router.get('/admin/orders', email === '' ? {} : { email }, {
        preserveState: true,
        onStart: () => (isLoading.value = true),
        onFinish: () => (isLoading.value = false),
    });
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Orders" breakpoint="lg" />

        <p class="max-w-2xl text-sm text-muted-foreground">
            The 50 newest orders, or every order of one e-mail address. Open an order to read its timeline: payments,
            production, its history, and its open findings.
        </p>

        <Card class="p-4">
            <form class="flex flex-col gap-3 sm:flex-row sm:items-end" @submit.prevent="filterOrders">
                <FormField
                    class="flex-1"
                    label="Customer e-mail"
                    for="order-list-email"
                    hint="The exact address the order was placed with; leave it empty for the newest orders."
                >
                    <Input
                        id="order-list-email"
                        v-model="emailInput"
                        type="email"
                        autocomplete="off"
                        placeholder="kunde@example.com"
                    />
                </FormField>

                <Button type="submit" class="sm:w-auto" :disabled="isLoading">
                    <Search class="size-4" />
                    Show orders
                </Button>
            </form>
        </Card>

        <Card v-if="orders.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No order matches.
        </Card>

        <AdminOrdersTable v-else :orders="orders" />
    </section>
</template>
