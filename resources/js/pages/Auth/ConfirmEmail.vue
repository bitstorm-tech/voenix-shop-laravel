<script setup lang="ts">
import { Check, X } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthStatus from '@/components/auth/AuthStatus.vue';
import ShopLayout from '@/layouts/ShopLayout.vue';

defineOptions({ layout: ShopLayout });

defineProps<{
    confirmed: boolean;
}>();

const { t } = useI18n();
</script>

<template>
    <AuthCard>
        <AuthStatus
            v-if="confirmed"
            :icon="Check"
            :title="t('auth.confirmEmail.success.title')"
            :message="t('auth.confirmEmail.success.message')"
            :action-label="t('auth.confirmEmail.success.loginLink')"
            action-to="/login"
        />

        <AuthStatus
            v-else
            :icon="X"
            :title="t('auth.confirmEmail.error.title')"
            :message="t('auth.confirmEmail.error.invalidLink')"
            :action-label="t('auth.confirmEmail.error.loginLink')"
            action-to="/login"
            action-variant="outline"
            variant="error"
        />
    </AuthCard>
</template>
