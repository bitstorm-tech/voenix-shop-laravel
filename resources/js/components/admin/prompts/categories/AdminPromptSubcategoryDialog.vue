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
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useDialogForm } from '@/composables/useDialogForm';
import type { PromptCategory, PromptSubcategory } from '@/types/promptCategory';

const props = withDefaults(
    defineProps<{
        subcategory: PromptSubcategory | null;
        categories: PromptCategory[];
        initialCategoryId?: number | null;
    }>(),
    {
        initialCategoryId: null,
    },
);

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 200;
const MAX_DESCRIPTION_LENGTH = 1000;
const NONE_CATEGORY_VALUE = 'none';

// The server trims the text and turns a blank description into null.
const form = useForm({
    prompt_category_id: null as number | null,
    name: '',
    description: '',
    active: true,
});
const deletion = useForm<{ prompt_subcategory?: string }>({});

const isEditMode = computed(() => props.subcategory !== null);
const title = computed(() => (isEditMode.value ? 'Edit Prompt Subcategory' : 'New Prompt Subcategory'));
const url = computed(() =>
    props.subcategory ? `/admin/prompt-subcategories/${props.subcategory.id}` : '/admin/prompt-subcategories',
);
const busy = computed(() => form.processing || deletion.processing);

const categorySelectValue = computed({
    get: () => form.prompt_category_id?.toString() ?? NONE_CATEGORY_VALUE,
    set: (value: string) => {
        form.prompt_category_id = value === NONE_CATEGORY_VALUE ? null : Number(value);
        form.clearErrors('prompt_category_id');
    },
});

function hasCategory(categoryId: number | null | undefined) {
    return typeof categoryId === 'number' && props.categories.some((category) => category.id === categoryId);
}

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.subcategory?.id, props.initialCategoryId],
    resetForm() {
        const initialCategoryId = props.subcategory?.prompt_category_id ?? props.initialCategoryId ?? null;
        form.defaults({
            prompt_category_id: hasCategory(initialCategoryId) ? initialCategoryId : null,
            name: props.subcategory?.name ?? '',
            description: props.subcategory?.description ?? '',
            active: props.subcategory?.active ?? true,
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function update(field: 'name' | 'description', value: string | number) {
    form[field] = String(value);
    form.clearErrors(field);
}

function saveSubcategory() {
    form.submit(isEditMode.value ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function deleteSubcategory() {
    deletion.delete(url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
        onError: () => (isDeleteDialogOpen.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="w-[calc(100%-2rem)] max-w-xl rounded-xl" @interact-outside.prevent>
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="saveSubcategory">
                <Alert v-if="deletion.errors.prompt_subcategory" variant="destructive">
                    {{ deletion.errors.prompt_subcategory }}
                </Alert>

                <div class="grid gap-5">
                    <FormField
                        label="Category"
                        for="prompt-subcategory-category"
                        :error="form.errors.prompt_category_id"
                    >
                        <Select v-model="categorySelectValue" :disabled="busy">
                            <SelectTrigger
                                id="prompt-subcategory-category"
                                :aria-invalid="form.errors.prompt_category_id ? true : undefined"
                            >
                                <SelectValue placeholder="Select category" />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem :value="NONE_CATEGORY_VALUE">Select category</SelectItem>
                                <SelectItem
                                    v-for="category in categories"
                                    :key="category.id"
                                    :value="category.id.toString()"
                                >
                                    {{ category.name }}{{ category.active ? '' : ' (Inactive)' }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                    </FormField>

                    <FormField label="Name" for="prompt-subcategory-name" :error="form.errors.name">
                        <Input
                            id="prompt-subcategory-name"
                            :model-value="form.name"
                            type="text"
                            placeholder="e.g. Minimalist portraits"
                            :maxlength="MAX_NAME_LENGTH"
                            :aria-invalid="form.errors.name ? true : undefined"
                            @update:model-value="update('name', $event)"
                        />
                    </FormField>

                    <FormField
                        label="Description"
                        for="prompt-subcategory-description"
                        :error="form.errors.description"
                        hint="Optional admin context for this subcategory."
                    >
                        <Textarea
                            id="prompt-subcategory-description"
                            :model-value="form.description"
                            rows="5"
                            placeholder="Optional description"
                            :maxlength="MAX_DESCRIPTION_LENGTH"
                            :aria-invalid="form.errors.description ? true : undefined"
                            @update:model-value="update('description', $event)"
                        />
                    </FormField>
                </div>

                <CheckboxCard id="prompt-subcategory-active" v-model="form.active" class="bg-muted/20">
                    <span class="block font-medium text-foreground">Active</span>
                    <span class="mt-1 block text-sm leading-6 text-muted-foreground">
                        Active subcategories and their eligible prompts are available in the storefront.
                    </span>
                </CheckboxCard>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="subcategory">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Subcategory
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete prompt subcategory?"
                            :description="`This permanently deletes ${subcategory.name}. This action cannot be undone.`"
                            confirm-label="Delete Subcategory"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-prompt-subcategory"
                            @confirm="deleteSubcategory"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Subcategory' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
