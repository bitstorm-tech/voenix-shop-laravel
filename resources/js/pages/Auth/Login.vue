<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthHeader from '@/components/auth/AuthHeader.vue';
import ResendConfirmationAlert from '@/components/auth/ResendConfirmationAlert.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
import { translateMessage } from '@/i18n';
import { withRedirect } from '@/lib/redirect';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

defineProps<{
    status: string | null;
    redirect: string | null;
}>();

const EMAIL_NOT_CONFIRMED = 'auth.login.errors.emailNotConfirmed';

const { t } = useI18n();

const email = shallowRef('');
</script>

<template>
    <AuthCard>
        <AuthHeader :title="t('auth.login.title')" :subtitle="t('auth.login.subtitle')" />

        <Form
            v-slot="{ errors, processing }"
            action="/login"
            method="post"
            :reset-on-error="['password']"
            class="space-y-6"
        >
            <input v-if="redirect" type="hidden" name="redirect" :value="redirect" />

            <ResendConfirmationAlert
                v-if="errors.email === EMAIL_NOT_CONFIRMED || status === 'auth.resendConfirmation.success'"
                :email="email"
                :message="t(EMAIL_NOT_CONFIRMED)"
                :sent="status === 'auth.resendConfirmation.success'"
            />

            <div class="flex flex-col gap-2">
                <Label for="email">
                    {{ t('auth.login.email') }}
                </Label>
                <Input
                    id="email"
                    v-model="email"
                    name="email"
                    type="email"
                    :placeholder="t('auth.login.emailPlaceholder')"
                    required
                    autocomplete="email"
                    :aria-invalid="errors.email ? true : undefined"
                />
                <p v-if="errors.email && errors.email !== EMAIL_NOT_CONFIRMED" class="text-sm text-destructive">
                    {{ translateMessage(errors.email) }}
                </p>
            </div>

            <div class="flex flex-col gap-2">
                <div class="flex items-center justify-between gap-4">
                    <Label for="password">
                        {{ t('auth.login.password') }}
                    </Label>
                    <Link
                        href="/forgot-password"
                        class="text-sm font-medium text-primary hover:text-primary-hover hover:underline"
                    >
                        {{ t('auth.login.forgotPasswordLink') }}
                    </Link>
                </div>
                <PasswordInput
                    id="password"
                    name="password"
                    required
                    autocomplete="current-password"
                    :label="t('common.showPassword')"
                />
                <p v-if="errors.password" class="text-sm text-destructive">{{ translateMessage(errors.password) }}</p>
            </div>

            <Button type="submit" size="lg" class="w-full" :disabled="processing">
                {{ processing ? t('auth.login.submitting') : t('auth.login.submit') }}
            </Button>

            <p class="text-center text-sm leading-6 text-muted-foreground sm:text-base">
                {{ t('auth.login.noAccount') }}
                <Link
                    :href="withRedirect('/register', redirect)"
                    class="text-primary hover:text-primary-hover hover:underline"
                >
                    {{ t('auth.login.registerLink') }}
                </Link>
            </p>
        </Form>
    </AuthCard>
</template>
