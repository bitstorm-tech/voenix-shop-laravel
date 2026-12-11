<script setup lang="ts">
import { Form, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import AddressForm from '@/components/shop/AddressForm.vue';
import ShippingCountriesAlert from '@/components/shop/ShippingCountriesAlert.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
import { useShippingCountries } from '@/composables/useShippingCountries';
import { translateMessage } from '@/i18n';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { type Address, addressFrom } from '@/types/address';
import type { ShippingCountry } from '@/types/country';

defineOptions({ layout: ShopLayout });

type StoredAddress = Partial<Record<keyof Address, string | null>> | null;

const props = defineProps<{
    profile: {
        email: string;
        created_at: string;
        shipping_address: StoredAddress;
        billing_address: StoredAddress;
        has_separate_billing_address: boolean;
    };
    countries: ShippingCountry[] | null;
    status: string | null;
}>();

const { t } = useI18n();
const { countries, failed, loading, retry } = useShippingCountries(() => props.countries);

const addresses = useForm({
    shipping_address: addressFrom(props.profile.shipping_address),
    has_separate_billing_address: props.profile.has_separate_billing_address,
    billing_address: addressFrom(props.profile.billing_address),
});

/** Without a shippable list there is no shipping country to save, so the form stays blocked. */
const countriesUnavailable = computed(() => countries.value.length === 0);

function handleSaveAddresses() {
    if (countriesUnavailable.value) return;
    addresses
        .transform((data) => ({
            ...data,
            billing_address: data.has_separate_billing_address ? data.billing_address : null,
        }))
        .put('/profile', { errorBag: 'addresses', preserveScroll: true });
}

function formatDate(dateString: string) {
    return new Date(dateString).toLocaleDateString('de-DE', {
        year: 'numeric',
        month: 'long',
        day: 'numeric',
    });
}
</script>

<template>
    <div class="mx-auto max-w-2xl space-y-8 py-8 pb-12 sm:py-12">
        <div class="flex flex-col gap-2 sm:flex-row sm:items-baseline sm:justify-between">
            <h1 class="font-heading text-2xl font-bold tracking-tight sm:text-3xl">
                {{ t('profile.title') }}
            </h1>
            <p class="text-sm text-muted-foreground">
                {{ t('profile.memberSince') }} {{ formatDate(profile.created_at) }}
            </p>
        </div>

        <Alert v-if="status" variant="info" class="border-success-border bg-success-surface text-success-foreground">
            {{ translateMessage(status) }}
        </Alert>

        <div class="space-y-8">
            <!-- Addresses Section -->
            <Card as="form" class="space-y-6 bg-card p-6" @submit.prevent="handleSaveAddresses">
                <!-- Shipping Address -->
                <div>
                    <h2 class="mb-4 text-xl font-semibold">{{ t('profile.shippingAddress.title') }}</h2>
                    <AddressForm
                        v-model="addresses.shipping_address"
                        id-prefix="shipping"
                        :country-options="countries"
                        country-mode="select"
                        show-phone
                    />
                </div>

                <!-- Billing Address -->
                <div>
                    <h2 class="mb-4 text-xl font-semibold">{{ t('profile.billingAddress.title') }}</h2>
                    <div class="mb-4 flex items-center gap-2">
                        <Checkbox id="separate-billing" v-model="addresses.has_separate_billing_address" />
                        <Label for="separate-billing" class="cursor-pointer">
                            {{ t('profile.billingAddress.separateBilling') }}
                        </Label>
                    </div>
                    <AddressForm
                        v-if="addresses.has_separate_billing_address"
                        v-model="addresses.billing_address"
                        id-prefix="billing"
                        :country-options="countries"
                        country-mode="text"
                        show-phone
                    />
                </div>

                <ShippingCountriesAlert
                    v-if="countriesUnavailable"
                    :failed="failed"
                    :loading="loading"
                    @retry="retry"
                />

                <Alert v-if="addresses.hasErrors" variant="destructive">
                    <ul class="list-disc space-y-1 pl-4">
                        <li v-for="(message, field) in addresses.errors" :key="field">
                            {{ translateMessage(message) }}
                        </li>
                    </ul>
                </Alert>

                <div class="border-t pt-4">
                    <Button type="submit" :disabled="addresses.processing || countriesUnavailable">
                        {{ addresses.processing ? t('profile.savingAddresses') : t('profile.saveAddresses') }}
                    </Button>
                </div>
            </Card>

            <!-- Change Email Section -->
            <Card class="bg-card p-6">
                <Form
                    v-slot="{ errors, processing }"
                    action="/profile/email"
                    method="post"
                    error-bag="email"
                    reset-on-success
                    :reset-on-error="['current_password']"
                    :options="{ preserveScroll: true }"
                    class="space-y-6"
                >
                    <h2 class="text-xl font-semibold">{{ t('profile.changeEmail.title') }}</h2>
                    <div class="flex flex-col gap-2">
                        <Label>{{ t('profile.changeEmail.currentEmail') }}</Label>
                        <Input :model-value="profile.email" disabled />
                    </div>

                    <div class="flex flex-col gap-2">
                        <Label for="new-email">{{ t('profile.changeEmail.newEmail') }}</Label>
                        <Input
                            id="new-email"
                            name="new_email"
                            type="email"
                            :placeholder="t('profile.changeEmail.newEmailPlaceholder')"
                            required
                            :aria-invalid="errors.new_email ? true : undefined"
                        />
                        <p v-if="errors.new_email" class="text-sm text-destructive">
                            {{ translateMessage(errors.new_email) }}
                        </p>
                    </div>

                    <div class="flex flex-col gap-2">
                        <Label for="email-password">{{ t('profile.changeEmail.currentPassword') }}</Label>
                        <PasswordInput
                            id="email-password"
                            name="current_password"
                            required
                            autocomplete="current-password"
                            :label="t('common.showPassword')"
                        />
                        <p v-if="errors.current_password" class="text-sm text-destructive">
                            {{ translateMessage(errors.current_password) }}
                        </p>
                    </div>

                    <div class="border-t pt-4">
                        <Button type="submit" :disabled="processing">
                            {{ processing ? t('profile.changeEmail.submitting') : t('profile.changeEmail.submit') }}
                        </Button>
                    </div>
                </Form>
            </Card>

            <!-- Change Password Section -->
            <Card class="bg-card p-6">
                <Form
                    v-slot="{ errors, processing }"
                    action="/profile/password"
                    method="put"
                    error-bag="password"
                    reset-on-success
                    :reset-on-error="['current_password', 'password', 'password_confirmation']"
                    :options="{ preserveScroll: true }"
                    class="space-y-6"
                >
                    <h2 class="text-xl font-semibold">{{ t('profile.changePassword.title') }}</h2>
                    <div class="flex flex-col gap-2">
                        <Label for="current-password">{{ t('profile.changePassword.currentPassword') }}</Label>
                        <PasswordInput
                            id="current-password"
                            name="current_password"
                            required
                            autocomplete="current-password"
                            :label="t('common.showPassword')"
                        />
                        <p v-if="errors.current_password" class="text-sm text-destructive">
                            {{ translateMessage(errors.current_password) }}
                        </p>
                    </div>

                    <div class="flex flex-col gap-2">
                        <Label for="new-password">{{ t('profile.changePassword.newPassword') }}</Label>
                        <PasswordInput
                            id="new-password"
                            name="password"
                            minlength="8"
                            required
                            autocomplete="new-password"
                            :label="t('common.showPassword')"
                        />
                        <p v-if="errors.password" class="text-sm text-destructive">
                            {{ translateMessage(errors.password) }}
                        </p>
                    </div>

                    <div class="flex flex-col gap-2">
                        <Label for="confirm-password">{{ t('profile.changePassword.confirmPassword') }}</Label>
                        <PasswordInput
                            id="confirm-password"
                            name="password_confirmation"
                            required
                            autocomplete="new-password"
                            :label="t('common.showPassword')"
                        />
                    </div>

                    <div class="border-t pt-4">
                        <Button type="submit" :disabled="processing">
                            {{
                                processing ? t('profile.changePassword.submitting') : t('profile.changePassword.submit')
                            }}
                        </Button>
                    </div>
                </Form>
            </Card>
        </div>
    </div>
</template>
