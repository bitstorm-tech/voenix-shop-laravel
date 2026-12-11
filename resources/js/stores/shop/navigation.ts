import { router } from '@inertiajs/vue3';
import { shallowRef } from 'vue';

const reads = new Set(['/products', '/wizard', '/orders', '/checkout', '/cart', '/profile']);
export const failedRead = shallowRef<URL>();
export const restoringCart = shallowRef(false);

export function canRetryRead(path: string) {
    return reads.has(path);
}

export function retryRead(url: URL) {
    router.get(url, {}, { fresh: true, preserveState: !restoringCart.value && url.href === window.location.href });
}

export function watchShopNavigation() {
    let pending: URL | undefined;
    router.on('start', ({ detail: { visit } }) => {
        if (visit.async) return;
        failedRead.value = undefined;
        pending =
            visit.method === 'get' && visit.url.origin === window.location.origin && canRetryRead(visit.url.pathname)
                ? visit.url
                : undefined;
    });
    router.on('finish', ({ detail: { visit } }) => {
        if (!visit.async) pending = undefined;
    });

    function failed() {
        if (!pending) return;
        failedRead.value = pending;
        return false;
    }

    router.on('networkError', failed);
    router.on('httpException', ({ detail: { response } }) => {
        if (response.status >= 500) return failed();
    });

    // History restores Inertia props without contacting the shop. Never submit that snapshot.
    function restore() {
        failedRead.value = undefined;
        restoringCart.value = ['/cart', '/checkout'].includes(window.location.pathname);
        if (restoringCart.value) retryRead(new URL(window.location.href));
    }

    const [navigation] = performance.getEntriesByType('navigation') as PerformanceNavigationTiming[];
    let returning = navigation?.type === 'back_forward';
    router.on('navigate', ({ detail }) => {
        if (!detail.visitId || returning) restore();
        returning = false;
    });
    router.on('success', () => {
        restoringCart.value = false;
    });
    router.on('error', () => {
        restoringCart.value = false;
    });
    window.addEventListener('pageshow', (event) => {
        if (event.persisted) restore();
    });
}
