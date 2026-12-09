<script setup lang="ts">
import { computed, shallowRef } from 'vue';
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
    order: number | null;
}>();

const emailInput = shallowRef(props.email ?? '');
const orderInput = shallowRef(props.order === null ? '' : String(props.order));
const isLoading = shallowRef(false);

/** Accepts the order number as the producer sees it (`ORD-42`) or just its digits. */
const orderId = computed(() => /^(?:ORD-)?(\d{1,15})$/i.exec(orderInput.value.trim())?.[1] ?? null);
const isOrderInvalid = computed(() => orderInput.value.trim() !== '' && orderId.value === null);

function filterOrders() {
    const query: Record<string, string> = {};
    const email = emailInput.value.trim();
    if (email !== '') {
        query.email = email;
    }
    if (orderId.value !== null) {
        query.order = orderId.value;
    }
    router.get('/admin/orders', query, {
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
            The 50 newest orders, every order of one e-mail address, or one order by its number. Open an order to read
            its timeline: payments, production, its history, its open findings, and its production documents.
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

                <FormField
                    class="sm:w-48"
                    label="Order number"
                    for="order-list-number"
                    :error="isOrderInvalid ? 'Enter a number such as 42 or ORD-42.' : null"
                >
                    <Input id="order-list-number" v-model="orderInput" autocomplete="off" placeholder="ORD-42" />
                </FormField>

                <Button type="submit" class="sm:w-auto" :disabled="isLoading || isOrderInvalid">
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
