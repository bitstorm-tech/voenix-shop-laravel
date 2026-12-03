<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { router } from '@inertiajs/vue3';
import { Webhook } from 'lucide-vue-next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import type { SpodWebhookReport, SpodWebhookState, SpodWebhookStatus } from '@/types/production';

const props = defineProps<{ destinationId: number; report: SpodWebhookReport | undefined }>();

const isBusy = shallowRef(false);

const allActive = computed(
    () =>
        props.report !== undefined &&
        props.report.problem === null &&
        props.report.subscriptions.every((item) => item.state === 'ACTIVE'),
);

const STATE_LABELS: Record<SpodWebhookState, string> = {
    ACTIVE: 'active',
    MISSING: 'missing',
    WRONG_URL: 'wrong URL',
};

function hint(item: SpodWebhookStatus): string | undefined {
    return item.other_hosts.length > 0 ? `Also subscribed: ${item.other_hosts.join(', ')}` : undefined;
}

function register() {
    router.post(
        `/admin/production-destinations/${props.destinationId}/spod-webhook-subscription`,
        {},
        {
            preserveScroll: true,
            onStart: () => (isBusy.value = true),
            onFinish: () => (isBusy.value = false),
        },
    );
}
</script>

<template>
    <div class="flex flex-wrap items-center gap-2 text-sm" :data-testid="`destination-webhooks-${destinationId}`">
        <span class="font-medium text-foreground">Webhooks:</span>
        <span v-if="report === undefined" class="text-muted-foreground">Checking...</span>
        <template v-else>
            <Badge
                v-for="item in report.subscriptions"
                :key="item.event_type"
                :variant="item.state === 'ACTIVE' ? 'success' : 'warning'"
                :title="hint(item)"
            >
                {{ item.event_type }}: {{ STATE_LABELS[item.state] }}
            </Badge>
            <span v-if="report.problem" class="text-destructive">{{ report.problem }}</span>
        </template>
        <Button
            v-if="report !== undefined && !allActive"
            type="button"
            variant="outline"
            size="sm"
            :disabled="isBusy"
            :data-testid="`destination-webhooks-register-${destinationId}`"
            @click="register"
        >
            <Webhook class="size-4" />
            {{ isBusy ? 'Working...' : 'Register webhooks' }}
        </Button>
    </div>
</template>
