import { router } from '@inertiajs/vue3';
import { computed, onMounted, onUnmounted, shallowRef, toValue, type MaybeRefOrGetter } from 'vue';
import type { Order, OrderPaymentStatus } from '@/types/order';

/**
 * The waiting ladder, in milliseconds. It is deliberately finite: a payment confirmation arrives
 * through Mollie's webhook, and each reload also asks Mollie, so a handful of reads repairs a missed
 * webhook; after the last one the page offers a manual refresh instead.
 */
const REFRESH_DELAYS_MS = [3000, 6000, 12000, 24000, 48000];

/** A payment that reached one of these will never become `PAID`; waiting for it is pointless. */
const TERMINAL_PAYMENT_STATUSES: readonly OrderPaymentStatus[] = ['FAILED', 'CANCELED', 'EXPIRED'];

/** Keeps the page's `order` prop fresh with a bounded, backing-off partial reload while it waits. */
export function useOrderStatusRefresh(order: MaybeRefOrGetter<Order | null>) {
    const isRefreshing = shallowRef(false);
    const hasFailed = shallowRef(false);
    /** True while another automatic refresh is scheduled. */
    const isWaiting = shallowRef(false);

    let timer: ReturnType<typeof setTimeout> | null = null;
    let refreshCount = 0;

    const status = computed(() => toValue(order)?.status ?? null);
    const paymentStatus = computed(() => toValue(order)?.payment_status ?? null);
    const total = computed(() => toValue(order)?.total ?? 0);

    const isPaid = computed(() => status.value === 'PAID' || paymentStatus.value === 'PAID');
    const isCancelled = computed(() => status.value === 'CANCELLED');
    const hasTerminalPayment = computed(
        () => paymentStatus.value !== null && TERMINAL_PAYMENT_STATUSES.includes(paymentStatus.value),
    );

    /** Nothing this page could wait for is still open. */
    const isSettled = computed(() => isPaid.value || isCancelled.value || hasTerminalPayment.value);

    /** The order is still open and the ladder is used up, so the customer has to ask themselves. */
    const hasStoppedWaiting = computed(() => !hasFailed.value && !isSettled.value && !isWaiting.value);

    function refresh(): Promise<void> {
        return new Promise((resolve) => {
            if (isRefreshing.value) {
                resolve();
                return;
            }
            router.reload({
                only: ['order'],
                onStart: () => (isRefreshing.value = true),
                onSuccess: () => (hasFailed.value = false),
                onError: () => (hasFailed.value = true),
                onHttpException: () => {
                    hasFailed.value = true;
                },
                onNetworkError: () => {
                    hasFailed.value = true;
                },
                onFinish: () => {
                    isRefreshing.value = false;
                    resolve();
                },
            });
        });
    }

    /** One manual read, outside the ladder: it neither restarts nor extends the automatic waiting. */
    async function refreshNow(): Promise<void> {
        cancelScheduledRefresh();
        await refresh();
    }

    function scheduleRefresh() {
        const delay = REFRESH_DELAYS_MS[refreshCount];
        if (delay === undefined || toValue(order) === null || isSettled.value || hasFailed.value) {
            isWaiting.value = false;
            return;
        }

        isWaiting.value = true;
        timer = setTimeout(() => {
            timer = null;
            refreshCount += 1;
            void refresh().then(scheduleRefresh);
        }, delay);
    }

    function cancelScheduledRefresh() {
        if (timer !== null) {
            clearTimeout(timer);
            timer = null;
        }
        isWaiting.value = false;
    }

    // The page arrives with a fresh order, so the ladder starts with its first delay...
    onMounted(scheduleRefresh);
    onUnmounted(cancelScheduledRefresh);

    return {
        status,
        paymentStatus,
        total,
        isRefreshing,
        hasFailed,
        isPaid,
        isCancelled,
        hasTerminalPayment,
        isSettled,
        isWaiting,
        hasStoppedWaiting,
        refreshNow,
    };
}
