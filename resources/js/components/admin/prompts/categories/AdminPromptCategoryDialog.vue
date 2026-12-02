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
import { useDialogForm } from '@/composables/useDialogForm';
import type { PromptCategory } from '@/types/promptCategory';

const props = withDefaults(
    defineProps<{
        category: PromptCategory | null;
        canDelete?: boolean;
        deleteDisabledReason?: string | null;
    }>(),
    {
        canDelete: true,
        deleteDisabledReason: null,
    },
);

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 200;

const form = useForm({
    name: '',
    active: true,
});
// A refused delete, such as of a category that still has subcategories, reports its reason under `prompt_category`.
const deletion = useForm<{ prompt_category?: string }>({});

const isEditMode = computed(() => props.category !== null);
const title = computed(() => (isEditMode.value ? 'Edit Prompt Category' : 'New Prompt Category'));
const url = computed(() =>
    props.category ? `/admin/prompt-categories/${props.category.id}` : '/admin/prompt-categories',
);
const busy = computed(() => form.processing || deletion.processing);

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.category?.id],
    resetForm() {
        form.defaults({
            name: props.category?.name ?? '',
            active: props.category?.active ?? true,
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function updateName(value: string | number) {
    form.name = String(value);
    form.clearErrors('name');
}

function saveCategory() {
    form.submit(isEditMode.value ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function deleteCategory() {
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

            <form class="space-y-5" @submit.prevent="saveCategory">
                <Alert v-if="deletion.errors.prompt_category" variant="destructive">
                    {{ deletion.errors.prompt_category }}
                </Alert>

                <FormField label="Name" for="prompt-category-name" :error="form.errors.name">
                    <Input
                        id="prompt-category-name"
                        :model-value="form.name"
                        type="text"
                        placeholder="e.g. Portrait Styles"
                        :maxlength="MAX_NAME_LENGTH"
                        :aria-invalid="form.errors.name ? true : undefined"
                        @update:model-value="updateName"
                    />
                </FormField>

                <CheckboxCard id="prompt-category-active" v-model="form.active" class="bg-muted/20">
                    <span class="block font-medium text-foreground">Active</span>
                    <span class="mt-1 block text-sm leading-6 text-muted-foreground">
                        Active categories and their eligible prompts are available in the storefront.
                    </span>
                </CheckboxCard>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="category">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy || !canDelete"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Category
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete prompt category?"
                            :description="`This permanently deletes ${category.name}. This action cannot be undone.`"
                            confirm-label="Delete Category"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-prompt-category"
                            @confirm="deleteCategory"
                        />
                    </template>

                    <p
                        v-if="category && !canDelete && deleteDisabledReason"
                        class="text-sm text-muted-foreground sm:mr-auto"
                    >
                        {{ deleteDisabledReason }}
                    </p>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Category' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
