<script setup lang="ts">
import { Form } from '@inertiajs/vue3';
import { useI18n } from 'vue-i18n';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';

/**
 * The retry path for a login refused because the address was never confirmed. The server answers
 * alike whether or not the address exists, so the sent state says nothing about the account.
 */
defineProps<{
    email: string;
    message: string;
    sent: boolean;
}>();

const { t } = useI18n();
</script>

<template>
    <Alert v-if="sent" variant="info" class="border-success/20 bg-success-surface text-success">
        <p class="m-0 leading-5">
            {{ t('auth.resendConfirmation.success') }}
        </p>
    </Alert>

    <Alert v-else variant="destructive" class="space-y-3">
        <p class="m-0 leading-5">
            {{ message }}
        </p>
        <Form v-slot="{ processing }" action="/email-confirmations" method="post" :options="{ preserveScroll: true }">
            <input type="hidden" name="email" :value="email" />
            <Button type="submit" variant="outline" size="sm" class="w-full sm:w-auto" :disabled="processing">
                {{ t('auth.resendConfirmation.action') }}
            </Button>
        </Form>
    </Alert>
</template>
