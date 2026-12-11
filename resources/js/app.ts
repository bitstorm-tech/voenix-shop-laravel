import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import i18n from './i18n';
import { watchShopNavigation } from './stores/shop/navigation';

if (typeof window !== 'undefined') watchShopNavigation();

void createInertiaApp({
    serverHead: true,
    progress: {
        color: 'var(--primary)',
    },
    withApp: (app) => {
        app.use(i18n);
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
