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
import { useDialogForm } from '@/composables/useDialogForm';
import type { PromptSlot } from '@/types/promptSlot';

const props = withDefaults(
    defineProps<{
        /** The slot being edited, or `null` for a create. `slot` is a reserved template attribute. */
        slotItem: PromptSlot | null;
        canDelete?: boolean;
        deleteDisabledReason?: string | null;
    }>(),
    {
        canDelete: true,
        deleteDisabledReason: null,
    },
);

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 255;

const form = useForm({
    name: '',
});
// A refused delete, such as of a slot that still has variants, reports its reason under `prompt_slot`.
const deletion = useForm<{ prompt_slot?: string }>({});

const isEditMode = computed(() => props.slotItem !== null);
const title = computed(() => (isEditMode.value ? 'Edit Prompt Slot' : 'New Prompt Slot'));
const url = computed(() => (props.slotItem ? `/admin/prompt-slots/${props.slotItem.id}` : '/admin/prompt-slots'));
const busy = computed(() => form.processing || deletion.processing);

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.slotItem?.id],
    resetForm() {
        form.defaults({ name: props.slotItem?.name ?? '' });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function updateName(value: string | number) {
    form.name = String(value);
    form.clearErrors('name');
}

function saveSlot() {
    form.submit(isEditMode.value ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function deleteSlot() {
    if (!props.canDelete) {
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
        <DialogContent class="w-[calc(100%-2rem)] max-w-lg rounded-xl" @interact-outside.prevent>
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="saveSlot">
                <Alert v-if="deletion.errors.prompt_slot" variant="destructive">
                    {{ deletion.errors.prompt_slot }}
                </Alert>

                <FormField label="Name" for="prompt-slot-name" :error="form.errors.name">
                    <Input
                        id="prompt-slot-name"
                        :model-value="form.name"
                        type="text"
                        placeholder="e.g. Subject"
                        :maxlength="MAX_NAME_LENGTH"
                        :aria-invalid="form.errors.name ? true : undefined"
                        @update:model-value="updateName"
                    />
                </FormField>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="slotItem">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy || !canDelete"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Slot
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete prompt slot?"
                            :description="`This permanently deletes ${slotItem.name}. This action cannot be undone.`"
                            confirm-label="Delete Slot"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-prompt-slot"
                            @confirm="deleteSlot"
                        />
                    </template>

                    <p
                        v-if="slotItem && !canDelete && deleteDisabledReason"
                        class="text-sm text-muted-foreground sm:mr-auto"
                    >
                        {{ deleteDisabledReason }}
                    </p>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Slot' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
