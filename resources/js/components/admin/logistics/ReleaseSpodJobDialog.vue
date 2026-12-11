<script setup lang="ts">
import { computed, watch } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group';

/**
 * Releases a SPOD job the submission quarantined after two creations nobody knows the outcome of.
 * Releasing starts a paid production, so the dialog keeps the three guards of the runbook: the
 * admin chooses what the partner's backoffice shows, types the job's reference by hand, and the
 * server records the release with the admin. The submit stays disabled until the typed reference
 * matches and the decision is complete. On a cancelled order releasing only clears the quarantine:
 * the job is never submitted or confirmed again.
 */
const props = withDefaults(defineProps<{ job: { job_id: number; order_id: number } | null; cancelled?: boolean }>(), {
    cancelled: false,
});

const open = defineModel<boolean>('open', { required: true });

const form = useForm({
    decision: null as 'NOT_CREATED' | 'CREATED' | null,
    external_reference: '',
    confirmation: '',
});

/** The reference the partner's backoffice shows for this job, and the one to type. */
const reference = computed(() => (props.job === null ? '' : `ORD-${props.job.order_id}-JOB-${props.job.job_id}`));

const canSubmit = computed(
    () =>
        !form.processing &&
        props.job !== null &&
        form.confirmation === reference.value &&
        (form.decision === 'NOT_CREATED' || (form.decision === 'CREATED' && form.external_reference.trim() !== '')),
);

watch(open, (isOpen) => {
    if (isOpen) {
        form.reset();
        form.clearErrors();
    }
});

function confirmRelease() {
    if (!canSubmit.value || props.job === null) {
        return;
    }

    form.transform((data) => ({
        decision: data.decision,
        external_reference: data.decision === 'CREATED' ? data.external_reference.trim() : null,
        confirmation: data.confirmation,
    })).post(`/admin/production-jobs/${props.job.job_id}/spod-release`, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent @interact-outside.prevent class="w-[calc(100%-2rem)] max-w-lg rounded-xl">
            <DialogHeader>
                <DialogTitle>Release {{ reference }}</DialogTitle>
                <DialogDescription v-if="cancelled">
                    Twice in a row nobody learned whether the partner created this order. This order is cancelled, so
                    releasing clears the quarantine without creating or confirming a partner order. Search the partner's
                    backoffice for {{ reference }} first and cancel any existing order there.
                </DialogDescription>
                <DialogDescription v-else>
                    Twice in a row nobody learned whether the partner created this order. Search the partner's
                    backoffice for {{ reference }} first: releasing starts a paid production, and a wrong order id
                    confirms somebody else's order.
                </DialogDescription>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="confirmRelease">
                <div class="space-y-2">
                    <Label>What the backoffice shows</Label>
                    <RadioGroup
                        :model-value="form.decision ?? undefined"
                        class="flex flex-col items-start gap-2"
                        :disabled="form.processing"
                        @update:model-value="form.decision = $event as 'NOT_CREATED' | 'CREATED'"
                    >
                        <RadioGroupItem value="NOT_CREATED" data-testid="release-not-created">
                            {{
                                cancelled
                                    ? 'No order with this reference: clear quarantine'
                                    : 'No order with this reference: create it again'
                            }}
                        </RadioGroupItem>
                        <RadioGroupItem value="CREATED" data-testid="release-created">
                            {{
                                cancelled
                                    ? 'An order exists: record its partner id without confirming'
                                    : 'Exactly one order: adopt its id and confirm it'
                            }}
                        </RadioGroupItem>
                    </RadioGroup>
                    <p v-if="form.errors.decision" class="text-sm text-destructive">{{ form.errors.decision }}</p>
                </div>

                <div v-if="form.decision === 'CREATED'" class="space-y-2">
                    <Label for="release-external-reference">The partner's order id</Label>
                    <Input
                        id="release-external-reference"
                        v-model="form.external_reference"
                        type="text"
                        maxlength="128"
                        :disabled="form.processing"
                    />
                    <p v-if="form.errors.external_reference" class="text-sm text-destructive">
                        {{ form.errors.external_reference }}
                    </p>
                </div>

                <div class="space-y-2">
                    <Label for="release-confirmation">Type {{ reference }} to confirm</Label>
                    <Input
                        id="release-confirmation"
                        v-model="form.confirmation"
                        type="text"
                        autocomplete="off"
                        :disabled="form.processing"
                    />
                    <p v-if="form.errors.confirmation" class="text-sm text-destructive">
                        {{ form.errors.confirmation }}
                    </p>
                </div>

                <DialogFooter class="gap-2">
                    <Button type="button" variant="outline" :disabled="form.processing" @click="open = false">
                        Cancel
                    </Button>
                    <Button type="submit" :disabled="!canSubmit" data-testid="confirm-release">
                        {{ form.processing ? 'Releasing...' : 'Release job' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
