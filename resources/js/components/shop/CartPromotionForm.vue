<script setup lang="ts">
import { Link, router, useForm } from '@inertiajs/vue3';
import { computed, shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import { CheckCircle2, Loader2, Tag, X } from 'lucide-vue-next';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import type { AppliedPromotion } from '@/types/shop';

defineProps<{ appliedPromotion: AppliedPromotion | null }>();

const { t } = useI18n();
const form = useForm({ promotion_code: '' });
const isRemoving = shallowRef(false);
const isLoading = computed(() => form.processing || isRemoving.value);
/** The backend names why it refused a code as the field's message: a `PROMOTION_*` reason. */
const errorCode = computed(() => form.errors.promotion_code ?? null);
const isLoginRequired = computed(() => errorCode.value === 'PROMOTION_LOGIN_REQUIRED');
const errorKeys: Record<string, string> = {
    PROMOTION_INVALID_CODE: 'cart.promotion.errors.invalidCode',
    PROMOTION_INACTIVE: 'cart.promotion.errors.inactive',
    PROMOTION_NOT_STARTED: 'cart.promotion.errors.notStarted',
    PROMOTION_EXPIRED: 'cart.promotion.errors.expired',
    PROMOTION_TOTAL_EXHAUSTED: 'cart.promotion.errors.totalExhausted',
    PROMOTION_PER_USER_EXHAUSTED: 'cart.promotion.errors.perUserExhausted',
    PROMOTION_REMOVE_FAILED: 'cart.promotion.errors.removeFailed',
};

/**
 * A refusal outside the validation (throttled, server error, no connection) stays on the cart as
 * the form's message; Inertia would otherwise replace the cart with the error page or say nothing.
 */
function failedWith(code: string) {
    return () => {
        form.setError('promotion_code', code);
        return false;
    };
}
const errorMessageKey = computed(() =>
    errorCode.value ? (errorKeys[errorCode.value] ?? 'cart.promotion.errors.applicationFailed') : null,
);

function submitPromotion() {
    if (!form.promotion_code.trim() || isLoading.value) {
        return;
    }

    form.transform((data) => ({ promotion_code: data.promotion_code.trim() })).post('/cart/promotion', {
        preserveScroll: true,
        onSuccess: () => form.reset(),
        onHttpException: failedWith('PROMOTION_APPLICATION_FAILED'),
        onNetworkError: failedWith('PROMOTION_APPLICATION_FAILED'),
    });
}

function removePromotion() {
    form.clearErrors();
    router.delete('/cart/promotion', {
        preserveScroll: true,
        onStart: () => (isRemoving.value = true),
        onFinish: () => (isRemoving.value = false),
        onHttpException: failedWith('PROMOTION_REMOVE_FAILED'),
        onNetworkError: failedWith('PROMOTION_REMOVE_FAILED'),
    });
}
</script>

<template>
    <section class="space-y-3" data-testid="cart-promotion-form">
        <div class="flex items-center gap-2">
            <Tag class="size-4 text-muted-foreground" />
            <h3 class="font-heading text-sm font-semibold">{{ t('cart.promotion.title') }}</h3>
        </div>

        <div
            v-if="appliedPromotion"
            class="flex items-center justify-between gap-3 rounded-lg border border-success/30 bg-success/5 p-3"
        >
            <div class="flex min-w-0 items-start gap-2">
                <CheckCircle2 class="mt-0.5 size-4 shrink-0 text-success" />
                <div class="min-w-0">
                    <p class="truncate text-sm font-medium">{{ appliedPromotion.name }}</p>
                    <p class="text-xs text-muted-foreground">
                        {{ t('cart.promotion.applied') }}:
                        <span class="font-mono font-medium">{{ appliedPromotion.promotion_code }}</span>
                    </p>
                </div>
            </div>
            <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                :disabled="isLoading"
                :aria-label="t('cart.promotion.remove')"
                data-testid="cart-promotion-remove"
                @click="removePromotion"
            >
                <X class="size-4" />
            </Button>
        </div>

        <form class="space-y-2" @submit.prevent="submitPromotion">
            <Label for="cart-promotion-code">{{ t('cart.promotion.codeLabel') }}</Label>
            <div class="flex gap-2">
                <Input
                    id="cart-promotion-code"
                    v-model="form.promotion_code"
                    :placeholder="t('cart.promotion.codePlaceholder')"
                    :disabled="isLoading"
                    :aria-invalid="errorCode ? true : undefined"
                    autocomplete="off"
                />
                <Button type="submit" variant="outline" :disabled="isLoading || !form.promotion_code.trim()">
                    <Loader2 v-if="isLoading" class="size-4 animate-spin" />
                    <span v-else>{{ t('cart.promotion.apply') }}</span>
                </Button>
            </div>
        </form>

        <Alert v-if="errorCode" :variant="isLoginRequired ? 'info' : 'destructive'">
            <template v-if="isLoginRequired">
                <p>{{ t('cart.promotion.errors.loginRequired') }}</p>
                <div class="mt-2 flex flex-wrap gap-2">
                    <Button as-child type="button" size="sm">
                        <Link href="/login">{{ t('cart.promotion.login') }}</Link>
                    </Button>
                    <Button as-child type="button" size="sm" variant="outline">
                        <Link href="/register">
                            {{ t('cart.promotion.register') }}
                        </Link>
                    </Button>
                </div>
            </template>
            <p v-else-if="errorMessageKey">{{ t(errorMessageKey) }}</p>
        </Alert>
    </section>
</template>
