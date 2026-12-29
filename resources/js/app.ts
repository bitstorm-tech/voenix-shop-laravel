import '../css/app.css';
import { createInertiaApp, http, router } from '@inertiajs/vue3';
import i18n from './i18n';
import { watchShopNavigation } from './stores/shop/navigation';

if (typeof window !== 'undefined') {
    watchShopNavigation();
    // So the server's own messages come in the language chosen in the shop...
    http.onRequest((request) => ({
        ...request,
        headers: { ...request.headers, 'Accept-Language': i18n.global.locale.value },
    }));
}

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
