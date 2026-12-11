<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';

defineProps<{ failed: boolean; loading: boolean }>();
defineEmits<{ retry: [] }>();
const { t } = useI18n();
</script>

<template>
    <Alert variant="destructive">
        <p>{{ t(failed ? 'checkout.errors.countriesUnavailable' : 'checkout.errors.noCountries') }}</p>
        <Button class="mt-3" type="button" variant="outline" size="sm" :disabled="loading" @click="$emit('retry')">
            {{ t('checkout.address.retryCountries') }}
        </Button>
    </Alert>
</template>
