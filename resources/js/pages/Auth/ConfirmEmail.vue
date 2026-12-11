<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import { Check, MailCheck } from 'lucide-vue-next';
import { shallowRef } from 'vue';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthStatus from '@/components/auth/AuthStatus.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

defineProps<{
    email: string;
    confirmed: boolean;
    status: string | null;
}>();

const { t } = useI18n();
const resendFailed = shallowRef(false);

/** A throttled or failed resend stays on the page as a message; Inertia would show the error page instead. */
function failed() {
    resendFailed.value = true;
    return false;
}
</script>

<template>
    <AuthCard>
        <AuthStatus
            v-if="confirmed"
            :icon="Check"
            :title="t('auth.confirmEmail.success.title')"
            :message="t('auth.confirmEmail.success.message')"
            :action-label="t('auth.confirmEmail.success.shopLink')"
            action-to="/"
        />

        <template v-else>
            <AuthStatus
                :icon="MailCheck"
                :title="t('auth.confirmEmail.pending.title')"
                :message="t('auth.confirmEmail.pending.message', { email })"
            />

            <Alert
                v-if="status === 'auth.confirmEmail.resent'"
                variant="info"
                class="mt-6 border-success/20 bg-success-surface text-success"
            >
                {{ t('auth.confirmEmail.resent') }}
            </Alert>
            <Alert v-else-if="status === 'auth.confirmEmail.invalidLink'" variant="destructive" class="mt-6">
                {{ t('auth.confirmEmail.invalidLink') }}
            </Alert>
            <Alert v-if="resendFailed" variant="destructive" class="mt-6">
                {{ t('auth.confirmEmail.resendFailed') }}
            </Alert>

            <Form
                v-slot="{ processing }"
                action="/verify-email"
                method="post"
                class="mt-6"
                :on-start="() => (resendFailed = false)"
                :on-http-exception="failed"
            >
                <Button type="submit" size="lg" class="w-full" :disabled="processing">
                    {{ t('auth.confirmEmail.pending.resend') }}
                </Button>
            </Form>

            <Button as-child variant="outline" size="lg" class="mt-3 w-full">
                <Link href="/logout?redirect=/" method="post" as="button">
                    {{ t('auth.confirmEmail.pending.logout') }}
                </Link>
            </Button>
        </template>
    </AuthCard>
</template>
