<script setup lang="ts">
import { computed } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { useI18n } from 'vue-i18n';
import { ShoppingCart } from 'lucide-vue-next';
import type { SharedProps } from '@/types/shop';

const { t } = useI18n();
const page = usePage<SharedProps>();
const totalItems = computed(() => page.props.cart_items_count);
</script>

<template>
    <Link
        href="/cart"
        :aria-label="t('cart.title')"
        class="relative inline-flex items-center justify-center p-2 text-foreground hover:text-muted-foreground transition-colors"
    >
        <ShoppingCart class="size-5" aria-hidden="true" />
        <span
            v-if="totalItems > 0"
            class="absolute -right-1 -top-1 flex size-5 items-center justify-center rounded-full bg-primary text-xs font-medium text-primary-foreground"
        >
            {{ totalItems > 99 ? '99+' : totalItems }}
        </span>
    </Link>
</template>
