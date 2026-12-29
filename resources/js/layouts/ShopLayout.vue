<script setup lang="ts">
import { Head, Link, usePage } from '@inertiajs/vue3';
import { computed, watchEffect } from 'vue';
import { useI18n } from 'vue-i18n';
import ShopFooter from '@/components/shop/Footer.vue';
import ShopHeader from '@/components/shop/Header.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Toaster } from '@/components/ui/toast';
import { useLocaleSync } from '@/stores/shared/locale';
import { failedRead, restoringCart, retryRead } from '@/stores/shop/navigation';

const { t, te, locale } = useI18n();
const page = usePage();
useLocaleSync();

// The `pageTitles.*` key of each page component that uses this layout.
const PAGE_TITLE_KEYS: Record<string, string> = {
    'Shop/Home': 'home',
    'Shop/Products': 'products',
    'Shop/Wizard': 'wizard',
    'Shop/Editor': 'editor',
    'Shop/Cart': 'cart',
    'Shop/Checkout': 'checkout',
    'Shop/OrderConfirmation': 'order-confirmation',
    'Shop/OrderLink': 'order-link',
    'Shop/Orders': 'orders',
    'Shop/About': 'about',
    'Shop/Faq': 'faq',
    'Shop/Privacy': 'privacy',
    'Shop/Terms': 'terms',
    'Shop/Shipping': 'shipping',
    'Shop/Returns': 'returns',
    'Shop/Payment': 'payment',
    'Shop/Imprint': 'imprint',
    'Profile/Edit': 'profile',
    'Auth/Login': 'login',
    'Auth/Register': 'register',
    'Auth/ForgotPassword': 'forgot-password',
    'Auth/NewPassword': 'reset-password',
    'Auth/ConfirmEmail': 'confirm-email',
    'Auth/ConfirmChangeEmail': 'confirm-change-email',
};

const isFullBleed = computed(() => page.component === 'Shop/Home');
const isWide = computed(() => page.component === 'Shop/Editor');
const shouldRenderFooter = computed(() => page.component !== 'Shop/Wizard' && page.component !== 'Shop/Editor');
const mainClass = computed(() =>
    isFullBleed.value || isWide.value
        ? 'flex-1 w-full'
        : 'flex-1 w-full px-4 pt-4 pb-0 md:max-w-7xl md:mx-auto md:px-8 md:pt-8 md:pb-0',
);
const legalBarRoutes = ['imprint', 'privacy', 'terms'] as const;

// Through Inertia's head manager, because it would put the server's German title back after every visit.
const title = computed(() => {
    const name =
        page.component === 'Auth/NewPassword' && page.props.invited ? 'set-password' : PAGE_TITLE_KEYS[page.component];
    const key = `pageTitles.${name ?? ''}`;
    return te(key) ? `${t(key)} | Voenix` : 'Voenix';
});

watchEffect(() => {
    document.documentElement.lang = locale.value;
});
</script>

<template>
    <Head :title="title" />
    <div class="flex min-h-dvh flex-col overflow-x-clip">
        <ShopHeader />

        <main :class="mainClass">
            <Alert v-if="page.flash.remember_address_failed === true" variant="warning" class="mb-4">
                {{ t('checkout.errors.rememberAddressFailed') }}
            </Alert>
            <Alert v-if="page.props.notice" variant="warning" role="status" class="mb-4">
                {{ page.props.notice }}
            </Alert>
            <Alert v-if="failedRead" variant="destructive" class="sticky top-2 z-50 mb-4 bg-background shadow-md">
                <p>{{ t('errorPage.readFailed') }}</p>
                <Button type="button" variant="outline" size="sm" class="mt-2" @click="retryRead(failedRead)">
                    {{ t('errorPage.retry') }}
                </Button>
            </Alert>
            <slot v-if="!restoringCart" />
        </main>

        <ShopFooter v-if="shouldRenderFooter" />
        <!-- Legal links must stay reachable on footerless pages; the mobile bottom padding clears their fixed bottom controls. -->
        <nav
            v-else
            data-testid="legal-bar"
            class="flex flex-wrap justify-center gap-x-2 px-4 pt-3 pb-[calc(7rem+env(safe-area-inset-bottom,0px))] text-xs text-muted-foreground md:pb-3"
        >
            <template v-for="(name, index) in legalBarRoutes" :key="name">
                <span v-if="index > 0" aria-hidden="true">·</span>
                <Link :href="`/${name}`" class="hover:text-foreground hover:underline">
                    {{ t(`pageTitles.${name}`) }}
                </Link>
            </template>
        </nav>

        <Toaster />
    </div>
</template>
