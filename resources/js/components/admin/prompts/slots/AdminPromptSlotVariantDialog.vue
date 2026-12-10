<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useDialogForm } from '@/composables/useDialogForm';
import type { PromptSlot, PromptSlotVariant } from '@/types/promptSlot';

const props = defineProps<{
    slotVariant: PromptSlotVariant | null;
    /** The slot the variant is created in, or belongs to: a variant never changes its slot. */
    slotItem: PromptSlot | null;
}>();

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 255;
const MAX_PROMPT_LENGTH = 10000;
const MAX_DESCRIPTION_LENGTH = 1000;
const MAX_LLM_LENGTH = 255;

// The server trims the text, turns blank optional fields into null, and ignores the slot on an update.
const form = useForm({
    prompt_slot_id: null as number | null,
    name: '',
    prompt: '',
    description: '',
    llm: '',
});
const deletion = useForm<{ prompt_slot_variant?: string }>({});

const isEditMode = computed(() => props.slotVariant !== null);
const title = computed(() => (isEditMode.value ? 'Edit Prompt Slot Variant' : 'New Prompt Slot Variant'));
const url = computed(() =>
    props.slotVariant ? `/admin/prompt-slot-variants/${props.slotVariant.id}` : '/admin/prompt-slot-variants',
);
const busy = computed(() => form.processing || deletion.processing);

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.slotVariant?.id, props.slotItem?.id],
    resetForm() {
        form.defaults({
            prompt_slot_id: props.slotItem?.id ?? null,
            name: props.slotVariant?.name ?? '',
            prompt: props.slotVariant?.prompt ?? '',
            description: props.slotVariant?.description ?? '',
            llm: props.slotVariant?.llm ?? '',
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function update(field: 'name' | 'prompt' | 'description' | 'llm', value: string | number) {
    form[field] = String(value);
    form.clearErrors(field);
}

function saveSlotVariant() {
    form.submit(isEditMode.value ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

const canDelete = computed(() => (props.slotVariant?.prompts_count ?? 0) === 0);

function deleteSlotVariant() {
    if (!canDelete.value) {
        return;
    }

    deletion.delete(url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
        onError: () => (isDeleteDialogOpen.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="w-[calc(100%-2rem)] max-w-3xl rounded-xl" @interact-outside.prevent>
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="saveSlotVariant">
                <Alert v-if="deletion.errors.prompt_slot_variant" variant="destructive">
                    {{ deletion.errors.prompt_slot_variant }}
                </Alert>

                <div
                    class="rounded-lg border border-border bg-muted/20 px-4 py-3 text-sm text-muted-foreground"
                    :class="form.errors.prompt_slot_id && 'border-destructive/30 bg-destructive/8 text-destructive'"
                >
                    <span class="font-medium text-foreground">Prompt slot</span>
                    <div v-if="slotItem" class="mt-1">{{ slotItem.name }} (#{{ slotItem.id }})</div>
                    <div v-else class="mt-1">No slot selected.</div>
                    <p v-if="form.errors.prompt_slot_id" class="mt-2 text-sm text-destructive">
                        {{ form.errors.prompt_slot_id }}
                    </p>
                </div>

                <div class="grid gap-5 md:grid-cols-2">
                    <FormField label="Name" for="prompt-slot-variant-name" :error="form.errors.name">
                        <Input
                            id="prompt-slot-variant-name"
                            :model-value="form.name"
                            type="text"
                            placeholder="e.g. Portrait"
                            :maxlength="MAX_NAME_LENGTH"
                            :aria-invalid="form.errors.name ? true : undefined"
                            @update:model-value="update('name', $event)"
                        />
                    </FormField>

                    <FormField label="LLM (optional)" for="prompt-slot-variant-llm" :error="form.errors.llm">
                        <Input
                            id="prompt-slot-variant-llm"
                            :model-value="form.llm"
                            type="text"
                            placeholder="Optional model hint"
                            :maxlength="MAX_LLM_LENGTH"
                            :aria-invalid="form.errors.llm ? true : undefined"
                            @update:model-value="update('llm', $event)"
                        />
                    </FormField>

                    <FormField
                        label="Prompt"
                        for="prompt-slot-variant-prompt"
                        class="md:col-span-2"
                        :error="form.errors.prompt"
                    >
                        <Textarea
                            id="prompt-slot-variant-prompt"
                            :model-value="form.prompt"
                            rows="8"
                            placeholder="Prompt text for this variant"
                            :maxlength="MAX_PROMPT_LENGTH"
                            :aria-invalid="form.errors.prompt ? true : undefined"
                            @update:model-value="update('prompt', $event)"
                        />
                    </FormField>

                    <FormField
                        label="Description (optional)"
                        for="prompt-slot-variant-description"
                        class="md:col-span-2"
                        :error="form.errors.description"
                    >
                        <Textarea
                            id="prompt-slot-variant-description"
                            :model-value="form.description"
                            rows="4"
                            placeholder="Optional admin context"
                            :maxlength="MAX_DESCRIPTION_LENGTH"
                            :aria-invalid="form.errors.description ? true : undefined"
                            @update:model-value="update('description', $event)"
                        />
                    </FormField>
                </div>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="slotVariant">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy || !canDelete"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Variant
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete prompt slot variant?"
                            :description="`This permanently deletes ${slotVariant.name}. This action cannot be undone.`"
                            confirm-label="Delete Variant"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-prompt-slot-variant"
                            @confirm="deleteSlotVariant"
                        />
                    </template>

                    <p v-if="slotVariant && !canDelete" class="text-sm text-muted-foreground sm:mr-auto">
                        Remove this variant from prompts first.
                    </p>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Variant' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
