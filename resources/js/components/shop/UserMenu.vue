<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { router, usePage } from '@inertiajs/vue3';
import { useI18n } from 'vue-i18n';
import { Package, User, LogOut, Shield, Truck } from 'lucide-vue-next';
import type { SharedProps } from '@/types/shop';
import { Select, SelectContent, SelectItem, SelectTrigger } from '@/components/ui/select';

const page = usePage<SharedProps>();
const user = computed(() => page.props.auth.user);
const { t } = useI18n();

const menuValue = ref('');

watch(menuValue, (value) => {
    if (value === 'admin') {
        router.visit('/admin');
    } else if (value === 'supplier') {
        router.visit('/supplier');
    } else if (value === 'profile') {
        router.visit('/profile');
    } else if (value === 'orders') {
        router.visit('/orders');
    } else if (value === 'logout') {
        router.post('/logout?redirect=/');
    }
    // Reset selection after action
    menuValue.value = '';
});
</script>

<template>
    <Select v-model="menuValue">
        <SelectTrigger class="h-auto w-auto gap-2 border-0 bg-transparent px-2 py-1.5 shadow-none focus:ring-0">
            <User class="size-4" />
            <span class="text-sm">{{ user?.first_name || user?.email }}</span>
        </SelectTrigger>
        <SelectContent align="end">
            <SelectItem v-if="user?.is_admin" value="admin">
                <span class="flex items-center">
                    <Shield class="mr-2 size-4" />
                    Admin
                </span>
            </SelectItem>
            <SelectItem v-if="user?.is_supplier" value="supplier">
                <span class="flex items-center">
                    <Truck class="mr-2 size-4" />
                    Supplier
                </span>
            </SelectItem>
            <SelectItem value="orders">
                <span class="flex items-center">
                    <Package class="mr-2 size-4" />
                    {{ t('mobileMenu.orders') }}
                </span>
            </SelectItem>
            <SelectItem value="profile">
                <span class="flex items-center">
                    <User class="mr-2 size-4" />
                    {{ t('mobileMenu.profile') }}
                </span>
            </SelectItem>
            <SelectItem value="logout">
                <span class="flex items-center">
                    <LogOut class="mr-2 size-4" />
                    {{ t('mobileMenu.logout') }}
                </span>
            </SelectItem>
        </SelectContent>
    </Select>
</template>
