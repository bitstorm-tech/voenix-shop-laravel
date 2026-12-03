<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { Check, X } from 'lucide-vue-next';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthHeader from '@/components/auth/AuthHeader.vue';
import AuthStatus from '@/components/auth/AuthStatus.vue';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
import { translateMessage } from '@/i18n';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

/**
 * The page of a password reset link, and of a supplier invitation: setting a first password and
 * resetting one are one operation, but nobody asked for the invitation, so its copy invites.
 */
const props = defineProps<{
    token: string;
    email: string;
    valid: boolean;
    invited: boolean;
    status: string | null;
}>();

const { t } = useI18n();

const copy = computed(() => (props.invited ? 'auth.setPassword' : 'auth.resetPassword'));
</script>

<template>
    <AuthCard>
        <AuthStatus
            v-if="status === 'passwordSet'"
            :icon="Check"
            :title="t(`${copy}.success.title`)"
            :message="t(`${copy}.success.message`)"
            :action-label="t(`${copy}.success.loginLink`)"
            action-to="/login"
        />

        <AuthStatus
            v-else-if="!valid"
            :icon="X"
            :title="t(`${copy}.invalid.title`)"
            :message="t(`${copy}.invalid.message`)"
            :action-label="t(`${copy}.invalid.requestLink`)"
            action-to="/forgot-password"
            action-variant="outline"
            variant="error"
        />

        <template v-else>
            <AuthHeader :title="t(`${copy}.title`)" :subtitle="t(`${copy}.subtitle`)" />

            <Form
                v-slot="{ errors, processing }"
                action="/reset-password"
                method="post"
                :reset-on-error="['password', 'password_confirmation']"
                class="space-y-6"
            >
                <input type="hidden" name="token" :value="token" />
                <input type="hidden" name="email" :value="email" autocomplete="username" />

                <p v-if="errors.email" class="text-sm text-destructive">{{ t(`${copy}.errors.invalidLink`) }}</p>

                <div class="flex flex-col gap-2">
                    <Label for="password">
                        {{ t(`${copy}.newPassword`) }}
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
                        {{ t(`${copy}.confirmPassword`) }}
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
                    {{ processing ? t(`${copy}.submitting`) : t(`${copy}.submit`) }}
                </Button>
            </Form>
        </template>
    </AuthCard>
</template>
