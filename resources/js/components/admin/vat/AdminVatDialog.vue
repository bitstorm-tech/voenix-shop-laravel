<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { CheckboxCard } from '@/components/ui/checkbox-card';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { useDialogForm } from '@/composables/useDialogForm';
import type { Vat } from '@/types/vat';

const props = defineProps<{
    vat: Vat | null;
}>();

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 255;
const MAX_VAT_PERCENT = 100;

// The server trims the text and turns a blank description into null.
const form = useForm({
    name: '',
    percent: '' as number | string,
    description: '',
    is_default: false,
});
// A refused delete, such as of a rate prices still use, reports its reason under `vat`.
const deletion = useForm<{ vat?: string }>({});

const title = computed(() => (props.vat ? 'Edit VAT' : 'New VAT'));
const url = computed(() => (props.vat ? `/admin/vat/${props.vat.id}` : '/admin/vat'));
const busy = computed(() => form.processing || deletion.processing);

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.vat?.id],
    resetForm() {
        form.defaults({
            name: props.vat?.name ?? '',
            percent: props.vat?.percent ?? '',
            description: props.vat?.description ?? '',
            is_default: props.vat?.is_default ?? false,
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function update(field: 'name' | 'percent', value: string | number) {
    form[field] = value as string;
    form.clearErrors(field);
}

function save() {
    form.submit(props.vat ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function destroy() {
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

            <form class="space-y-5" @submit.prevent="save">
                <FormField label="Name" for="vat-name" :error="form.errors.name">
                    <Input
                        id="vat-name"
                        :model-value="form.name"
                        type="text"
                        placeholder="e.g. Standard"
                        :maxlength="MAX_NAME_LENGTH"
                        :aria-invalid="form.errors.name ? true : undefined"
                        @update:model-value="update('name', $event)"
                    />
                </FormField>

                <FormField
                    label="Percent"
                    for="vat-percent"
                    :error="form.errors.percent"
                    :hint="`Enter a whole number from 0 to ${MAX_VAT_PERCENT}.`"
                >
                    <Input
                        id="vat-percent"
                        :model-value="form.percent"
                        type="number"
                        inputmode="numeric"
                        min="0"
                        :max="MAX_VAT_PERCENT"
                        step="1"
                        placeholder="e.g. 19"
                        :aria-invalid="form.errors.percent ? true : undefined"
                        @update:model-value="update('percent', $event)"
                    />
                </FormField>

                <FormField label="Description" for="vat-description" :error="form.errors.description">
                    <Textarea
                        id="vat-description"
                        v-model="form.description"
                        rows="3"
                        placeholder="Optional description"
                    />
                </FormField>

                <CheckboxCard
                    id="vat-is-default"
                    v-model="form.is_default"
                    class="bg-muted/20"
                    content-class="block space-y-1.5"
                >
                    <span class="block font-medium text-foreground">Default</span>
                    <span class="block text-sm leading-6 text-muted-foreground">
                        Mark this VAT as the system default. Any other entry currently marked as default will be
                        unmarked.
                    </span>
                </CheckboxCard>

                <Alert v-if="deletion.errors.vat" variant="destructive">
                    {{ deletion.errors.vat }}
                </Alert>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="vat">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete VAT
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete VAT entry?"
                            :description="`This permanently deletes ${vat.name}. This action cannot be undone.`"
                            confirm-label="Delete VAT"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-vat"
                            @confirm="destroy"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save VAT' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
