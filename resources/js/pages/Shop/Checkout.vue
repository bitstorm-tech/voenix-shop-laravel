<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed, shallowRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { ArrowLeft, CircleCheck, CreditCard, Loader2, Tag } from 'lucide-vue-next';
import AddressForm from '@/components/shop/AddressForm.vue';
import ShippingCountriesAlert from '@/components/shop/ShippingCountriesAlert.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { useShippingCountries } from '@/composables/useShippingCountries';
import { useToast } from '@/composables/useToast';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { calculateCartTotals } from '@/lib/cartTotals';
import { checkoutErrorKey } from '@/lib/checkoutErrors';
import { formatPrice } from '@/lib/formatPrice';
import { useCheckoutForm } from '@/stores/shop/checkout';
import { type Address, addressFrom } from '@/types/address';
import type { ShippingCountry } from '@/types/country';
import type { CartView } from '@/types/shop';

defineOptions({ layout: ShopLayout });

type StoredAddress = Partial<Record<keyof Address, string | null>> | null;

const props = defineProps<{
    cart: CartView;
    countries: ShippingCountry[] | null;
    /** The signed-in customer's contact and addresses, which fill the form; `null` for a guest. */
    profile: { email: string; shipping_address: StoredAddress; billing_address: StoredAddress } | null;
}>();

const SHIPPING_COUNTRY_FIELD = 'shipping_address.country';
const SHIPPING_PHONE_FIELD = 'shipping_address.phone';
const BILLING_COUNTRY_PATTERN = /^[A-Z]{2}$/;

const { t } = useI18n();
const { countries, failed, loading, retry } = useShippingCountries(() => props.countries);
const { toast } = useToast();

const shippingAddress = addressFrom(props.profile?.shipping_address ?? null);
shippingAddress.country = shippingAddress.country.trim().toUpperCase();
const form = useCheckoutForm(props.cart.id, props.profile?.email ?? null, {
    shipping_address: shippingAddress,
    email: props.profile?.email ?? '',
    same_as_shipping: props.profile?.billing_address == null,
    billing_address: addressFrom(props.profile?.billing_address ?? null),
    remember_shipping_address: false,
    remember_billing_address: false,
});
watch(
    countries,
    (options) => {
        if (options.some((country) => country.code === form.shipping_address.country)) {
            form.clearErrors(SHIPPING_COUNTRY_FIELD as never);
        } else if (!form.shipping_address.country && options.length) {
            form.shipping_address.country = options.find((country) => country.code === 'DE')?.code ?? options[0].code;
        }
    },
    { immediate: true },
);

const errors = computed(() => form.errors as Record<string, string | undefined>);

const termsAccepted = shallowRef(false);
/** The inline phone message appears once the customer has tried to place the order, not before. */
const hasAttemptedSubmit = shallowRef(false);
/** Stays true on the way to Mollie so a second click cannot double-submit while leaving the page. */
const isRedirecting = shallowRef(false);

/**
 * A SPOD article is shipped by the print-on-demand partner, who needs a phone number to deliver.
 * The server refuses such a cart without one, so the form demands it before it submits.
 */
const isPhoneRequired = computed(() => props.cart.items.some((item) => item.article_type === 'SPOD'));
const isPhoneMissing = computed(() => isPhoneRequired.value && form.shipping_address.phone.trim() === '');

const selectedShippingCountry = computed(
    () => countries.value.find((country) => country.code === form.shipping_address.country) ?? null,
);

function isAddressComplete(address: Address) {
    return Boolean(
        address.first_name &&
        address.last_name &&
        address.street &&
        address.house_number &&
        address.city &&
        address.postal_code,
    );
}

const isFormValid = computed(() => {
    if (isPhoneMissing.value || !isAddressComplete(form.shipping_address) || !form.email) {
        return false;
    }
    if (selectedShippingCountry.value === null) {
        return false;
    }
    // Shape only: an invoice may go anywhere, so the shippable list does not apply here.
    return (
        form.same_as_shipping ||
        (isAddressComplete(form.billing_address) && BILLING_COUNTRY_PATTERN.test(form.billing_address.country))
    );
});

const hasBillingCountryShape = computed(
    () => form.same_as_shipping || BILLING_COUNTRY_PATTERN.test(form.billing_address.country),
);

const hasUnavailableItem = computed(() => props.cart.items.some((item) => !item.available));
const isSubmitDisabled = computed(
    () => form.processing || isRedirecting.value || !selectedShippingCountry.value || hasUnavailableItem.value,
);

const shippingCountryError = computed(() =>
    errors.value[SHIPPING_COUNTRY_FIELD] || (countries.value.length > 0 && !selectedShippingCountry.value)
        ? t('checkout.errors.shippingCountryUnavailable')
        : null,
);

/** Whoever says it first, the browser after an attempt or the server, both mean the same thing. */
const phoneError = computed(() =>
    errors.value[SHIPPING_PHONE_FIELD] || (hasAttemptedSubmit.value && isPhoneMissing.value)
        ? t('checkout.errors.phoneRequiredForSpod')
        : null,
);

/** The message of the last refused submission, next to the button that repeats the attempt. */
const submitError = computed(() => {
    const key = checkoutErrorKey(errors.value.checkout);
    if (key) {
        return t(key);
    }
    if (shippingCountryError.value) {
        return shippingCountryError.value;
    }
    if (errors.value[SHIPPING_PHONE_FIELD]) {
        return t('checkout.errors.phoneRequiredForSpod');
    }
    return Object.keys(errors.value).length > 0 ? t('checkout.errors.generic') : null;
});

/** The same formula the server places the order with, so the preview matches to the cent. */
const checkoutTotals = computed(() =>
    calculateCartTotals(props.cart.subtotal, props.cart.applied_promotion, selectedShippingCountry.value),
);

const isZeroTotal = computed(() => selectedShippingCountry.value !== null && checkoutTotals.value.total === 0);
const paymentHint = computed(() => t(isZeroTotal.value ? 'checkout.paymentNotRequiredHint' : 'checkout.paymentHint'));
const submitLabel = computed(() => {
    if (form.processing || isRedirecting.value) {
        return t('checkout.submitting');
    }
    return t(isZeroTotal.value ? 'checkout.submitFree' : 'checkout.submit');
});

/** A new country or number makes the server's refusal stale, so the inline message goes with it. */
function updateShippingAddress(address: Address) {
    if (address.country !== form.shipping_address.country) {
        form.clearErrors(SHIPPING_COUNTRY_FIELD as never);
    }
    if (address.phone !== form.shipping_address.phone) {
        form.clearErrors(SHIPPING_PHONE_FIELD as never);
    }
    form.shipping_address = address;
}

function handleSubmit() {
    if (isSubmitDisabled.value) {
        return;
    }

    hasAttemptedSubmit.value = true;

    if (!hasBillingCountryShape.value) {
        toast({ title: t('checkout.errors.invalidBillingCountry'), variant: 'destructive' });
        return;
    }
    // Named on its own, because "fill in all required fields" would not explain why a field that
    // was optional a moment ago now is not.
    if (isPhoneMissing.value) {
        toast({ title: t('checkout.errors.phoneRequiredForSpod'), variant: 'destructive' });
        return;
    }
    if (!isFormValid.value) {
        toast({ title: t('checkout.errors.requiredFields'), variant: 'destructive' });
        return;
    }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(form.email)) {
        toast({ title: t('checkout.errors.invalidEmail'), variant: 'destructive' });
        return;
    }
    if (!termsAccepted.value) {
        toast({ title: t('checkout.errors.termsNotAccepted'), variant: 'destructive' });
        return;
    }

    form.transform((data) => ({
        shipping_address: { ...data.shipping_address, email: data.email },
        billing_address: data.same_as_shipping ? null : data.billing_address,
        remember_shipping_address: data.remember_shipping_address,
        remember_billing_address: !data.same_as_shipping && data.remember_billing_address,
    })).post('/checkout', {
        preserveScroll: true,
        // Mollie leaves the app entirely; the free path lands on the confirmation inside it.
        onStart: () => (isRedirecting.value = true),
        onError: () => {
            isRedirecting.value = false;
            toast({ title: submitError.value ?? t('checkout.errors.generic'), variant: 'destructive' });
        },
        onHttpException: () => {
            isRedirecting.value = false;
        },
        onNetworkError: () => {
            isRedirecting.value = false;
        },
    });
}
</script>

<template>
    <div class="space-y-6 pb-12">
        <div>
            <h1 class="font-heading text-2xl font-bold tracking-tight sm:text-3xl">{{ t('checkout.title') }}</h1>
        </div>

        <div class="grid grid-cols-1 gap-8 lg:grid-cols-3">
            <div class="space-y-6 lg:col-span-2">
                <Card class="bg-muted/30 p-6">
                    <h2 class="font-heading text-lg font-semibold">{{ t('checkout.shippingAddress') }}</h2>
                    <div class="mt-4 space-y-4">
                        <ShippingCountriesAlert
                            v-if="!countries.length"
                            :failed="failed"
                            :loading="loading"
                            @retry="retry"
                        />
                        <AddressForm
                            :model-value="form.shipping_address"
                            id-prefix="shipping"
                            :country-options="countries"
                            country-mode="select"
                            :country-error="shippingCountryError"
                            :email="form.email"
                            show-email
                            show-phone
                            :phone-required="isPhoneRequired"
                            :phone-error="phoneError"
                            @update:model-value="updateShippingAddress"
                            @update:email="form.email = $event"
                        />
                        <div v-if="profile" class="flex items-center gap-2">
                            <Checkbox id="rememberShipping" v-model="form.remember_shipping_address" />
                            <Label for="rememberShipping" class="cursor-pointer">{{
                                t('checkout.rememberAddress')
                            }}</Label>
                        </div>
                    </div>
                </Card>

                <Card class="bg-muted/30 p-6">
                    <h2 class="font-heading text-lg font-semibold">{{ t('checkout.billingAddress') }}</h2>
                    <div class="mt-4 flex items-center gap-2">
                        <Checkbox id="sameAsShipping" v-model="form.same_as_shipping" />
                        <Label for="sameAsShipping" class="cursor-pointer">{{ t('checkout.sameAsShipping') }}</Label>
                    </div>
                    <div v-if="!form.same_as_shipping" class="mt-4">
                        <AddressForm
                            v-model="form.billing_address"
                            id-prefix="billing"
                            :country-options="countries"
                            country-mode="text"
                        />
                        <div v-if="profile" class="mt-4 flex items-center gap-2">
                            <Checkbox id="rememberBilling" v-model="form.remember_billing_address" />
                            <Label for="rememberBilling" class="cursor-pointer">{{
                                t('checkout.rememberAddress')
                            }}</Label>
                        </div>
                    </div>
                </Card>

                <Card class="bg-muted/30 p-6">
                    <h2 class="font-heading text-lg font-semibold">{{ t('checkout.payment') }}</h2>
                    <div class="mt-4 flex items-start gap-3 text-sm text-muted-foreground">
                        <CircleCheck v-if="isZeroTotal" class="mt-0.5 size-5 shrink-0 text-success" />
                        <CreditCard v-else class="mt-0.5 size-5 shrink-0" />
                        <p>{{ paymentHint }}</p>
                    </div>
                </Card>
            </div>

            <div class="lg:col-span-1">
                <Card class="sticky top-6 bg-muted/30 p-6">
                    <h2 class="font-heading text-lg font-semibold">{{ t('checkout.orderSummary') }}</h2>

                    <div
                        v-if="cart.applied_promotion"
                        class="mt-4 flex min-w-0 items-start gap-2 rounded-lg border border-success/30 bg-success/5 p-3"
                        data-testid="checkout-applied-promotion"
                    >
                        <Tag class="mt-0.5 size-4 shrink-0 text-success" />
                        <div class="min-w-0">
                            <p class="truncate text-sm font-medium">{{ cart.applied_promotion.name }}</p>
                            <p class="text-xs text-muted-foreground">
                                {{ t('cart.promotion.applied') }}:
                                <span class="font-mono font-medium">{{ cart.applied_promotion.promotion_code }}</span>
                            </p>
                        </div>
                    </div>

                    <ul class="mt-4 divide-y divide-border text-sm">
                        <li
                            v-for="item in cart.items"
                            :key="item.id"
                            class="flex justify-between gap-2 py-3 first:pt-0"
                        >
                            <div class="min-w-0">
                                <p class="truncate font-medium">{{ item.article_name }}</p>
                                <p class="text-muted-foreground">{{ item.variant_name }} &times; {{ item.quantity }}</p>
                            </div>
                            <span class="shrink-0 font-medium tabular-nums">
                                {{ formatPrice((item.price + item.prompt_price) * item.quantity) }}
                            </span>
                        </li>
                    </ul>

                    <dl class="mt-4 space-y-3 border-t border-border pt-4 text-sm">
                        <div class="flex justify-between">
                            <dt class="text-muted-foreground">{{ t('cart.subtotal') }}</dt>
                            <dd class="font-medium tabular-nums" data-testid="checkout-subtotal">
                                {{ formatPrice(checkoutTotals.subtotal) }}
                            </dd>
                        </div>
                        <div class="flex justify-between">
                            <dt class="text-muted-foreground">{{ t('cart.shipping') }}</dt>
                            <dd class="font-medium tabular-nums" data-testid="checkout-shipping-cost">
                                <span v-if="selectedShippingCountry === null" class="text-muted-foreground">—</span>
                                <span v-else-if="checkoutTotals.shipping === 0" class="text-success">
                                    {{ t('cart.shippingFree') }}
                                </span>
                                <span v-else>{{ formatPrice(checkoutTotals.shipping) }}</span>
                            </dd>
                        </div>
                        <div v-if="checkoutTotals.discount > 0" class="flex justify-between text-success">
                            <dt>{{ t('cart.discount') }}</dt>
                            <dd class="font-medium tabular-nums" data-testid="checkout-discount-amount">
                                -{{ formatPrice(checkoutTotals.discount) }}
                            </dd>
                        </div>
                        <hr class="border-border" />
                        <div class="flex justify-between text-base font-semibold">
                            <dt>{{ t('cart.total') }}</dt>
                            <dd class="tabular-nums" data-testid="checkout-total">
                                {{ selectedShippingCountry === null ? '—' : formatPrice(checkoutTotals.total) }}
                            </dd>
                        </div>
                    </dl>

                    <div class="mt-6 flex items-start gap-2">
                        <Checkbox id="termsAccepted" v-model="termsAccepted" class="mt-0.5" />
                        <Label for="termsAccepted" class="cursor-pointer text-sm">
                            <i18n-t keypath="checkout.termsLabel" tag="span">
                                <template #link>
                                    <a href="/terms" target="_blank" class="underline hover:text-primary" @click.stop>{{
                                        t('checkout.termsLinkText')
                                    }}</a>
                                </template>
                            </i18n-t>
                        </Label>
                    </div>

                    <Alert v-if="hasUnavailableItem" variant="destructive" class="mt-4">
                        {{ t('checkout.errors.itemUnavailable') }}
                    </Alert>
                    <!-- PAYMENT_NOT_STARTED leaves the cart in place, so trying again is the offer. -->
                    <Alert
                        v-if="submitError"
                        variant="destructive"
                        class="mt-4 p-3 text-sm"
                        data-testid="checkout-submit-error"
                    >
                        {{ submitError }}
                    </Alert>

                    <Button class="mt-4 w-full" size="lg" :disabled="isSubmitDisabled" @click="handleSubmit">
                        <Loader2 v-if="form.processing || isRedirecting" class="size-4 animate-spin" />
                        {{ submitLabel }}
                    </Button>
                    <Button as-child variant="ghost" class="mt-2 w-full text-muted-foreground">
                        <Link href="/cart">
                            <ArrowLeft class="size-4" />
                            {{ t('checkout.backToCart') }}
                        </Link>
                    </Button>
                </Card>
            </div>
        </div>
    </div>
</template>
