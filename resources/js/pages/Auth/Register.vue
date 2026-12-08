<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { MailCheck } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthHeader from '@/components/auth/AuthHeader.vue';
import AuthStatus from '@/components/auth/AuthStatus.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
import { translateMessage } from '@/i18n';
import { withRedirect } from '@/lib/redirect';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

const props = defineProps<{
    status: string | null;
    redirect: string | null;
}>();

const loginUrl = withRedirect('/login', props.redirect);

const { t } = useI18n();
</script>

<template>
    <AuthCard>
        <AuthStatus
            v-if="status === 'auth.register.success'"
            :icon="MailCheck"
            :title="t('auth.register.success.title')"
            :message="t('auth.register.success.message')"
            :action-label="t('auth.register.success.loginLink')"
            :action-to="loginUrl"
            action-variant="outline"
        />

        <template v-else>
            <AuthHeader :title="t('auth.register.title')" :subtitle="t('auth.register.subtitle')" />

            <Form
                v-slot="{ errors, processing }"
                action="/register"
                method="post"
                :reset-on-error="['password', 'password_confirmation']"
                class="space-y-6"
            >
                <div class="flex flex-col gap-2">
                    <Label for="email">
                        {{ t('auth.register.email') }}
                    </Label>
                    <Input
                        id="email"
                        name="email"
                        type="email"
                        :placeholder="t('auth.register.emailPlaceholder')"
                        required
                        autocomplete="email"
                        :aria-invalid="errors.email ? true : undefined"
                    />
                    <p v-if="errors.email" class="text-sm text-destructive">{{ translateMessage(errors.email) }}</p>
                </div>

                <div class="flex flex-col gap-2">
                    <Label for="password">
                        {{ t('auth.register.password') }}
                    </Label>
                    <PasswordInput
                        id="password"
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
                    <Label for="password_confirmation">
                        {{ t('auth.register.confirmPassword') }}
                    </Label>
                    <PasswordInput
                        id="password_confirmation"
                        name="password_confirmation"
                        required
                        autocomplete="new-password"
                        :label="t('common.showPassword')"
                    />
                </div>

                <Button type="submit" size="lg" class="w-full" :disabled="processing">
                    {{ processing ? t('auth.register.submitting') : t('auth.register.submit') }}
                </Button>

                <p class="text-center text-sm leading-6 text-muted-foreground sm:text-base">
                    {{ t('auth.register.hasAccount') }}
                    <Link :href="loginUrl" class="text-primary hover:text-primary-hover hover:underline">
                        {{ t('auth.register.loginLink') }}
                    </Link>
                </p>
            </Form>
        </template>
    </AuthCard>
</template>
