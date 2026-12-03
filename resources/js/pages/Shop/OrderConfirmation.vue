<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { computed, shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { CheckCircle, CircleX, Clock, Loader2, RefreshCw } from 'lucide-vue-next';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { useOrderStatusRefresh } from '@/composables/useOrderStatusRefresh';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { checkoutErrorKey } from '@/lib/checkoutErrors';
import { formatPrice } from '@/lib/formatPrice';
import type { Order } from '@/types/order';

defineOptions({ layout: ShopLayout });

/** Mollie sends the customer back here with `?orderId=`; an order they may not read is `null`. */
const props = defineProps<{
    order_id: number | null;
    order: Order | null;
}>();

const { t } = useI18n();

const {
    paymentStatus,
    total,
    isRefreshing,
    hasFailed,
    isPaid,
    isCancelled,
    hasTerminalPayment,
    isWaiting,
    hasStoppedWaiting,
    refreshNow,
} = useOrderStatusRefresh(() => props.order);

const paymentError = shallowRef<string | null>(null);
/** Stays true on the way to Mollie so a second click cannot start a second request. */
const isRedirecting = shallowRef(false);

const isPaymentFailedState = computed(() => !isPaid.value && !isCancelled.value && hasTerminalPayment.value);

const confirmationTitle = computed(() => {
    if (isCancelled.value) {
        return t('checkout.confirmation.titleCancelled');
    }
    if (isPaymentFailedState.value) {
        switch (paymentStatus.value) {
            case 'CANCELED':
                return t('checkout.confirmation.titlePaymentCanceled');
            case 'EXPIRED':
                return t('checkout.confirmation.titlePaymentExpired');
            default:
                return t('checkout.confirmation.titlePaymentFailed');
        }
    }
    if (!isPaid.value) {
        return t('checkout.confirmation.titlePending');
    }

    // A free order is confirmed without ever having had a payment.
    return t(
        paymentStatus.value === 'PAID' ? 'checkout.confirmation.titlePaid' : 'checkout.confirmation.titleConfirmed',
    );
});

const confirmationDescription = computed(() => {
    if (isCancelled.value) {
        return t('checkout.confirmation.descriptionCancelled');
    }
    if (isPaymentFailedState.value) {
        switch (paymentStatus.value) {
            case 'CANCELED':
                return t('checkout.confirmation.descriptionPaymentCanceled');
            case 'EXPIRED':
                return t('checkout.confirmation.descriptionPaymentExpired');
            default:
                return t('checkout.confirmation.descriptionPaymentFailed');
        }
    }
    if (!isPaid.value) {
        return t('checkout.confirmation.descriptionPending');
    }

    return t(
        paymentStatus.value === 'PAID'
            ? 'checkout.confirmation.descriptionPaid'
            : 'checkout.confirmation.descriptionConfirmed',
    );
});

/** The retry exists exactly for an order that is placed but neither paid nor cancelled. */
const canRetryPayment = computed(() => !hasFailed.value && !isPaid.value && !isCancelled.value);

function retryFailed() {
    isRedirecting.value = false;
    paymentError.value = t('checkout.confirmation.retryPaymentFailed');
}

function retryPayment() {
    if (props.order === null || isRedirecting.value) {
        return;
    }

    paymentError.value = null;
    router.post(
        `/orders/${props.order.order_id}/payment`,
        {},
        {
            preserveScroll: true,
            onStart: () => (isRedirecting.value = true),
            onError: (errors) => {
                isRedirecting.value = false;
                paymentError.value = t(checkoutErrorKey(errors.checkout) ?? 'checkout.confirmation.retryPaymentFailed');
                // The confirmation this page waited for arrived elsewhere.
                if (errors.checkout === 'ORDER_ALREADY_PAID') {
                    void refreshNow();
                }
            },
            onHttpException: retryFailed,
            onNetworkError: retryFailed,
        },
    );
}
</script>

<template>
    <div class="flex min-h-[50vh] items-center justify-center pb-12">
        <div class="w-full max-w-md">
            <!-- No order number in the link: nothing to load, nothing to retry -->
            <Alert
                v-if="order_id === null"
                variant="destructive"
                class="p-8 text-center"
                data-testid="order-confirmation-missing-id"
            >
                <p class="text-sm text-destructive">{{ t('checkout.confirmation.missingOrderId') }}</p>
                <Button as-child variant="outline" class="mt-4 w-full">
                    <Link href="/orders">{{ t('checkout.confirmation.goToOrders') }}</Link>
                </Button>
            </Alert>

            <!-- Unknown or foreign order, or a reload that failed -->
            <Alert v-else-if="order === null || hasFailed" variant="destructive" class="p-8 text-center">
                <p class="text-sm text-destructive">{{ t('checkout.confirmation.error') }}</p>
                <Button
                    variant="outline"
                    class="mt-4 w-full"
                    :disabled="isRefreshing"
                    data-testid="order-status-refresh"
                    @click="refreshNow"
                >
                    <RefreshCw class="size-4" :class="{ 'animate-spin': isRefreshing }" />
                    {{ t('checkout.confirmation.refresh') }}
                </Button>
            </Alert>

            <Card v-else class="bg-muted/30 p-8 text-center">
                <div class="flex justify-center">
                    <div
                        :class="[
                            'flex size-16 items-center justify-center rounded-full',
                            isPaid
                                ? 'bg-success-surface'
                                : isPaymentFailedState
                                  ? 'bg-destructive-soft'
                                  : 'bg-warning-surface',
                        ]"
                        :data-testid="isPaymentFailedState ? 'order-payment-failed-icon' : undefined"
                    >
                        <CheckCircle v-if="isPaid" class="size-8 text-success" />
                        <CircleX v-else-if="isPaymentFailedState" class="size-8 text-destructive" />
                        <CircleX v-else-if="isCancelled" class="size-8 text-warning" />
                        <Clock v-else class="size-8 text-warning" />
                    </div>
                </div>

                <h1 class="mt-4 font-heading text-xl font-semibold">{{ confirmationTitle }}</h1>
                <p class="mt-2 text-sm text-muted-foreground">{{ confirmationDescription }}</p>

                <dl class="mt-6 space-y-2 text-sm">
                    <div class="flex justify-between">
                        <dt class="text-muted-foreground">{{ t('checkout.confirmation.orderId') }}</dt>
                        <dd class="font-medium">#{{ order.order_id }}</dd>
                    </div>
                    <div class="flex justify-between">
                        <dt class="text-muted-foreground">{{ t('cart.total') }}</dt>
                        <dd class="font-medium tabular-nums">{{ formatPrice(total) }}</dd>
                    </div>
                </dl>

                <!-- Waiting for the payment confirmation, on a bounded ladder -->
                <div
                    v-if="isWaiting"
                    class="mt-6 flex items-center justify-center gap-2 text-xs text-muted-foreground"
                    data-testid="order-status-waiting"
                >
                    <Loader2 class="size-3 animate-spin" />
                    {{ t('checkout.confirmation.waiting') }}
                </div>
                <p
                    v-else-if="hasStoppedWaiting"
                    class="mt-6 text-xs text-muted-foreground"
                    data-testid="order-status-waiting-stopped"
                >
                    {{ t('checkout.confirmation.waitingStopped') }}
                </p>

                <p v-if="paymentError" class="mt-4 text-sm text-destructive" data-testid="retry-payment-error">
                    {{ paymentError }}
                </p>

                <div v-if="canRetryPayment" class="mt-6 space-y-2">
                    <template v-if="isPaymentFailedState">
                        <Button
                            class="w-full"
                            size="lg"
                            :disabled="isRedirecting"
                            data-testid="retry-payment"
                            @click="retryPayment"
                        >
                            <Loader2 v-if="isRedirecting" class="size-4 animate-spin" />
                            {{ t('checkout.confirmation.retryPaymentAgain') }}
                        </Button>
                        <Button
                            variant="outline"
                            class="w-full"
                            :disabled="isRefreshing"
                            data-testid="order-status-refresh"
                            @click="refreshNow"
                        >
                            <RefreshCw class="size-4" :class="{ 'animate-spin': isRefreshing }" />
                            {{ t('checkout.confirmation.refresh') }}
                        </Button>
                    </template>
                    <template v-else>
                        <Button
                            variant="outline"
                            class="w-full"
                            :disabled="isRefreshing"
                            data-testid="order-status-refresh"
                            @click="refreshNow"
                        >
                            <RefreshCw class="size-4" :class="{ 'animate-spin': isRefreshing }" />
                            {{ t('checkout.confirmation.refresh') }}
                        </Button>
                        <Button
                            class="w-full"
                            :disabled="isRedirecting"
                            data-testid="retry-payment"
                            @click="retryPayment"
                        >
                            <Loader2 v-if="isRedirecting" class="size-4 animate-spin" />
                            {{ t('checkout.confirmation.retryPayment') }}
                        </Button>
                    </template>
                </div>

                <Button as-child variant="ghost" class="mt-6 w-full" size="lg">
                    <Link href="/products">{{ t('checkout.confirmation.continueShopping') }}</Link>
                </Button>
            </Card>
        </div>
    </div>
</template>
