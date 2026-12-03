<script setup lang="ts">
import { Check, X } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthStatus from '@/components/auth/AuthStatus.vue';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

/** `failed` means the new address got an account of its own after the change was requested. */
defineProps<{
    outcome: 'confirmed' | 'invalidLink' | 'failed';
}>();

const { t } = useI18n();
</script>

<template>
    <AuthCard>
        <AuthStatus
            v-if="outcome === 'confirmed'"
            :icon="Check"
            :title="t('auth.confirmChangeEmail.success.title')"
            :message="t('auth.confirmChangeEmail.success.message')"
            :action-label="t('auth.confirmChangeEmail.success.loginLink')"
            action-to="/login"
        />

        <AuthStatus
            v-else
            :icon="X"
            :title="t('auth.confirmChangeEmail.error.title')"
            :message="
                outcome === 'invalidLink'
                    ? t('auth.confirmChangeEmail.error.invalidLink')
                    : t('auth.confirmChangeEmail.error.message')
            "
            :action-label="t('auth.confirmChangeEmail.error.loginLink')"
            action-to="/login"
            action-variant="outline"
            variant="error"
        />
    </AuthCard>
</template>
