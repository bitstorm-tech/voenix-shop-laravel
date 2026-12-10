<script setup lang="ts">
import { computed, onBeforeUnmount, shallowRef, watch } from 'vue';
import { useForm, useHttp } from '@inertiajs/vue3';
import { ImagePlus, Pencil, Trash2 } from 'lucide-vue-next';
import AdminImageEditDialog from '@/components/admin/shared/AdminImageEditDialog.vue';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { CheckboxCard } from '@/components/ui/checkbox-card';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { FileInput } from '@/components/ui/file-input';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useClipboardImagePaste } from '@/composables/useClipboardImagePaste';
import { useDialogForm } from '@/composables/useDialogForm';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import { articleSubcategoryExampleImageUrl } from '@/lib/articleSubcategoryExampleImage';

const props = withDefaults(
    defineProps<{
        subcategory: ArticleSubcategory | null;
        categories: ArticleCategory[];
        initialCategoryId?: number | null;
    }>(),
    {
        initialCategoryId: null,
    },
);

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 200;
const MAX_DESCRIPTION_LENGTH = 1000;
const MAX_EXAMPLE_IMAGE_SIZE_BYTES = 10 * 1024 * 1024;
const ACCEPTED_EXAMPLE_IMAGE_TYPES = new Set(['image/jpeg', 'image/png', 'image/webp']);
const ACCEPTED_EXAMPLE_IMAGE_EXTENSIONS = ['.jpg', '.jpeg', '.png', '.webp'];
const NONE_CATEGORY_VALUE = 'none';

// The server trims the text and turns a blank description into null.
const form = useForm({
    article_category_id: null as number | null,
    name: '',
    description: '',
    example_image_filename: null as string | null,
    active: true,
});
const deletion = useForm<{ article_subcategory?: string }>({});
const upload = useHttp<{ file: File | null }, { filename: string }>({ file: null });

const selectedExampleImage = shallowRef<File | null>(null);
const selectedExampleImagePreviewUrl = shallowRef<string | null>(null);
const exampleImageError = shallowRef<string | null>(null);
const imageEditOpen = shallowRef(false);
const imageEditSource = shallowRef<File | string | null>(null);

const isEditMode = computed(() => props.subcategory !== null);
const title = computed(() => (isEditMode.value ? 'Edit Article Subcategory' : 'New Article Subcategory'));
const url = computed(() =>
    props.subcategory ? `/admin/article-subcategories/${props.subcategory.id}` : '/admin/article-subcategories',
);
const busy = computed(() => form.processing || upload.processing || deletion.processing);

const exampleImageErrorMessage = computed(() => exampleImageError.value ?? form.errors.example_image_filename);
const currentExampleImageUrl = computed(() =>
    form.example_image_filename ? articleSubcategoryExampleImageUrl(form.example_image_filename, 400) : null,
);
const exampleImagePreviewUrl = computed(() => selectedExampleImagePreviewUrl.value ?? currentExampleImageUrl.value);
const exampleImagePreviewLabel = computed(
    () => selectedExampleImage.value?.name ?? `Example image for ${form.name || 'subcategory'}`,
);
const exampleImageStatusLabel = computed(() => {
    if (selectedExampleImage.value) {
        return selectedExampleImage.value.name;
    }

    if (props.subcategory?.example_image_filename && form.example_image_filename === null) {
        return 'Image will be removed on save.';
    }

    return currentExampleImageUrl.value ? 'Current image' : 'No example image';
});
const imageUploadLabel = computed(() => (exampleImagePreviewUrl.value ? 'Replace Image' : 'Upload Image'));

const categorySelectValue = computed({
    get: () => form.article_category_id?.toString() ?? NONE_CATEGORY_VALUE,
    set: (value: string) => {
        form.article_category_id = value === NONE_CATEGORY_VALUE ? null : Number(value);
        form.clearErrors('article_category_id');
    },
});

function hasCategory(categoryId: number | null | undefined) {
    return typeof categoryId === 'number' && props.categories.some((category) => category.id === categoryId);
}

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.subcategory?.id, props.initialCategoryId],
    resetForm() {
        const initialCategoryId = props.subcategory?.article_category_id ?? props.initialCategoryId ?? null;
        form.defaults({
            article_category_id: hasCategory(initialCategoryId) ? initialCategoryId : null,
            name: props.subcategory?.name ?? '',
            description: props.subcategory?.description ?? '',
            example_image_filename: props.subcategory?.example_image_filename ?? null,
            active: props.subcategory?.active ?? true,
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
        clearSelectedExampleImage();
        exampleImageError.value = null;
    },
});

function update(field: 'name' | 'description', value: string | number) {
    form[field] = String(value);
    form.clearErrors(field);
}

function clearSelectedExampleImage() {
    if (selectedExampleImagePreviewUrl.value) {
        URL.revokeObjectURL(selectedExampleImagePreviewUrl.value);
    }

    selectedExampleImage.value = null;
    selectedExampleImagePreviewUrl.value = null;
}

function hasAcceptedExampleImageExtension(file: File) {
    const lowerName = file.name.toLowerCase();
    return ACCEPTED_EXAMPLE_IMAGE_EXTENSIONS.some((extension) => lowerName.endsWith(extension));
}

function validateExampleImage(file: File) {
    if (!ACCEPTED_EXAMPLE_IMAGE_TYPES.has(file.type) || !hasAcceptedExampleImageExtension(file)) {
        return 'Choose a JPG, PNG, or WebP image.';
    }

    if (file.size > MAX_EXAMPLE_IMAGE_SIZE_BYTES) {
        return 'Image must be at most 10 MB.';
    }

    return null;
}

/** A chosen or edited file is only previewed; it is uploaded when the subcategory is saved. */
function onExampleImageChange(files: File[]) {
    const file = files[0] ?? null;
    if (file === null) {
        return;
    }

    clearSelectedExampleImage();
    form.clearErrors('example_image_filename');
    exampleImageError.value = validateExampleImage(file);
    if (exampleImageError.value !== null) {
        return;
    }

    selectedExampleImage.value = file;
    selectedExampleImagePreviewUrl.value = URL.createObjectURL(file);
}

/** A chosen or pasted file goes through the edit dialog first; an invalid one is reported as before. */
function onExampleImageChosen(files: File[]) {
    const file = files[0];
    if (file && validateExampleImage(file) === null) {
        imageEditSource.value = file;
        imageEditOpen.value = true;
    } else {
        onExampleImageChange(files);
    }
}

/** Edits the image the preview shows: a chosen one not saved yet, or the stored one. */
function editExampleImage() {
    imageEditSource.value =
        selectedExampleImage.value ??
        (form.example_image_filename ? articleSubcategoryExampleImageUrl(form.example_image_filename, 1600) : null);
    imageEditOpen.value = imageEditSource.value !== null;
}

useClipboardImagePaste(
    (file) => onExampleImageChosen([file]),
    () => open.value && !busy.value && !imageEditOpen.value,
);

function removeImage() {
    clearSelectedExampleImage();
    exampleImageError.value = null;
    form.clearErrors('example_image_filename');
    form.example_image_filename = null;
}

/** Answers the stored name of a newly chosen file, or null when the upload was refused. */
async function uploadExampleImage(file: File): Promise<string | null> {
    upload.file = file;
    const stored = await upload.post('/admin/article-subcategory-example-images', {
        onError: (errors) => (exampleImageError.value = Object.values(errors)[0] ?? null),
    });
    if (!stored) {
        exampleImageError.value ??= 'Failed to upload the example image.';
        return null;
    }

    return stored.filename;
}

async function saveSubcategory() {
    if (busy.value || exampleImageError.value !== null) {
        return;
    }

    if (selectedExampleImage.value) {
        const filename = await uploadExampleImage(selectedExampleImage.value);
        if (filename === null) {
            return;
        }
        form.example_image_filename = filename;
        clearSelectedExampleImage();
    }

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

watch(open, (isOpen) => {
    if (!isOpen) {
        clearSelectedExampleImage();
    }
});

onBeforeUnmount(clearSelectedExampleImage);
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="w-[calc(100%-2rem)] max-w-xl rounded-xl" @interact-outside.prevent>
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="saveSubcategory">
                <Alert v-if="deletion.errors.article_subcategory" variant="destructive">
                    {{ deletion.errors.article_subcategory }}
                </Alert>

                <div class="grid gap-5">
                    <FormField
                        label="Category"
                        for="article-subcategory-category"
                        :error="form.errors.article_category_id"
                    >
                        <Select v-model="categorySelectValue" :disabled="busy">
                            <SelectTrigger
                                id="article-subcategory-category"
                                :aria-invalid="form.errors.article_category_id ? true : undefined"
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

                    <FormField label="Name" for="article-subcategory-name" :error="form.errors.name">
                        <Input
                            id="article-subcategory-name"
                            :model-value="form.name"
                            type="text"
                            placeholder="e.g. Espresso"
                            :maxlength="MAX_NAME_LENGTH"
                            :aria-invalid="form.errors.name ? true : undefined"
                            @update:model-value="update('name', $event)"
                        />
                    </FormField>

                    <FormField
                        label="Description"
                        for="article-subcategory-description"
                        :error="form.errors.description"
                        hint="Optional admin context for this subcategory."
                    >
                        <Textarea
                            id="article-subcategory-description"
                            :model-value="form.description"
                            rows="4"
                            placeholder="Optional description"
                            :maxlength="MAX_DESCRIPTION_LENGTH"
                            :aria-invalid="form.errors.description ? true : undefined"
                            @update:model-value="update('description', $event)"
                        />
                    </FormField>
                </div>

                <CheckboxCard id="article-subcategory-active" v-model="form.active" class="bg-muted/20">
                    <span class="block font-medium text-foreground">Active</span>
                    <span class="mt-1 block text-sm leading-6 text-muted-foreground">
                        Active subcategories and their eligible articles are available in the storefront.
                    </span>
                </CheckboxCard>

                <FormField
                    label="Example image"
                    for="article-subcategory-example-image"
                    :error="exampleImageErrorMessage"
                    hint="Optional preview shown in the storefront super menu. JPG, PNG, or WebP, max 10 MB. You can also paste an image from the clipboard."
                >
                    <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                        <div class="flex min-w-0 items-center gap-3">
                            <div
                                class="grid size-20 shrink-0 place-items-center overflow-hidden rounded-lg border border-border bg-muted/40"
                                data-testid="subcategory-example-image-preview"
                            >
                                <img
                                    v-if="exampleImagePreviewUrl"
                                    class="h-full w-full object-cover"
                                    :src="exampleImagePreviewUrl"
                                    :alt="exampleImagePreviewLabel"
                                />
                                <ImagePlus v-else class="size-6 text-muted-foreground" aria-hidden="true" />
                            </div>
                            <p class="min-w-0 truncate text-sm font-medium text-foreground">
                                {{ exampleImageStatusLabel }}
                            </p>
                        </div>

                        <div class="flex flex-wrap items-center gap-2">
                            <FileInput
                                id="article-subcategory-example-image"
                                accept=".jpg,.jpeg,.png,.webp,image/jpeg,image/png,image/webp"
                                button-test-id="subcategory-example-image-upload"
                                input-test-id="subcategory-example-image-input"
                                reset-on-select
                                size="sm"
                                variant="outline"
                                :disabled="busy"
                                @change="onExampleImageChosen"
                            >
                                <ImagePlus class="size-4" />
                                {{ imageUploadLabel }}
                            </FileInput>
                            <Button
                                v-if="exampleImagePreviewUrl"
                                type="button"
                                variant="outline"
                                size="sm"
                                :disabled="busy"
                                data-testid="subcategory-example-image-edit"
                                @click="editExampleImage"
                            >
                                <Pencil class="size-4" />
                                Edit
                            </Button>
                            <Button
                                v-if="exampleImagePreviewUrl"
                                type="button"
                                variant="outline"
                                size="sm"
                                :disabled="busy"
                                data-testid="subcategory-example-image-remove"
                                @click="removeImage"
                            >
                                <Trash2 class="size-4" />
                                Remove
                            </Button>
                        </div>
                    </div>
                    <AdminImageEditDialog
                        v-model:open="imageEditOpen"
                        :source="imageEditSource"
                        @apply="onExampleImageChange([$event])"
                    />
                </FormField>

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
                            title="Delete article subcategory?"
                            :description="`This permanently deletes ${subcategory.name}. This action cannot be undone.`"
                            confirm-label="Delete Subcategory"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-article-subcategory"
                            @confirm="deleteSubcategory"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ busy && !deletion.processing ? 'Saving...' : 'Save Subcategory' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
