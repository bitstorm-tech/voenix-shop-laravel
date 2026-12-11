<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { MailCheck } from 'lucide-vue-next';
import { useTemplateRef } from 'vue';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthHeader from '@/components/auth/AuthHeader.vue';
import AuthStatus from '@/components/auth/AuthStatus.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { translateMessage } from '@/i18n';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

defineProps<{
    status: string | null;
}>();

const { t } = useI18n();
const form = useTemplateRef<{ setError(field: string, message: string): void }>('form');

/** A throttled or failed request stays on the form as its message; Inertia would show the error page instead. */
function failed() {
    form.value?.setError('email', 'auth.forgotPassword.errors.generic');
    return false;
}
</script>

<template>
    <AuthCard>
        <AuthStatus
            v-if="status === 'auth.forgotPassword.success'"
            :icon="MailCheck"
            :title="t('auth.forgotPassword.success.title')"
            :message="t('auth.forgotPassword.success.message')"
            :action-label="t('auth.forgotPassword.success.loginLink')"
            action-to="/login"
            action-variant="outline"
        />

        <template v-else>
            <AuthHeader :title="t('auth.forgotPassword.title')" :subtitle="t('auth.forgotPassword.subtitle')" />

            <Form
                ref="form"
                v-slot="{ errors, processing }"
                action="/forgot-password"
                method="post"
                class="space-y-6"
                :on-http-exception="failed"
            >
                <div class="flex flex-col gap-2">
                    <Label for="email">
                        {{ t('auth.forgotPassword.email') }}
                    </Label>
                    <Input
                        id="email"
                        name="email"
                        type="email"
                        :placeholder="t('auth.forgotPassword.emailPlaceholder')"
                        required
                        autocomplete="email"
                        :aria-invalid="errors.email ? true : undefined"
                    />
                    <p v-if="errors.email" class="text-sm text-destructive">{{ translateMessage(errors.email) }}</p>
                </div>

                <Button type="submit" size="lg" class="w-full" :disabled="processing">
                    {{ processing ? t('auth.forgotPassword.submitting') : t('auth.forgotPassword.submit') }}
                </Button>

                <p class="text-center text-sm leading-6 text-muted-foreground sm:text-base">
                    <Link href="/login" class="text-primary hover:text-primary-hover hover:underline">
                        {{ t('auth.forgotPassword.backToLogin') }}
                    </Link>
                </p>
            </Form>
        </template>
    </AuthCard>
</template>
