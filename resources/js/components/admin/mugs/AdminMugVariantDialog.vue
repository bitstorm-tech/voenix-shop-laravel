<script setup lang="ts">
import { computed, reactive, shallowRef, watch } from 'vue';
import { useHttp } from '@inertiajs/vue3';
import AdminImageEditDialog from '@/components/admin/shared/AdminImageEditDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { ColorInput } from '@/components/ui/color-input';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { FileInput } from '@/components/ui/file-input';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useClipboardImagePaste } from '@/composables/useClipboardImagePaste';
import { mugVariantExampleImageUrl } from '@/lib/mugVariantExampleImage';
import type { MugVariantFormValue } from '@/types/mug';

interface Props {
    variant: MugVariantFormValue | null;
    isOnlyVariant?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
    isOnlyVariant: false,
});

const open = defineModel<boolean>('open', { required: true });

const emit = defineEmits<{
    (event: 'save', payload: MugVariantFormValue): void;
}>();

const MAX_NAME_LENGTH = 255;
const MAX_COLOR_LENGTH = 255;
const MAX_IMAGE_SIZE_BYTES = 10 * 1024 * 1024;
const ACCEPTED_IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/webp'];

interface FieldErrors {
    name?: string;
    inside_color_code?: string;
    outside_color_code?: string;
}

const form = reactive<MugVariantFormValue>({
    name: '',
    inside_color_code: '#ffffff',
    outside_color_code: '#ffffff',
    is_default: false,
    active: true,
    example_image_filename: null,
});
const fieldErrors = reactive<FieldErrors>({});
const upload = useHttp<{ file: File | null }, { filename: string }>({ file: null });
const imageError = shallowRef<string | null>(null);
const imageEditOpen = shallowRef(false);
const imageEditSource = shallowRef<File | string | null>(null);

// Invalidates in-flight uploads when the form is reset, so a slow response
// cannot land in a dialog that has since been reopened for another variant.
let uploadEpoch = 0;

const exampleImagePreviewUrl = computed(() =>
    form.example_image_filename ? mugVariantExampleImageUrl(form.example_image_filename, 200) : null,
);

const isEditMode = computed(() => props.variant !== null);
const title = computed(() => (isEditMode.value ? 'Edit Variant' : 'New Variant'));
const defaultLocked = computed(() => props.isOnlyVariant || (props.variant?.is_default ?? false));

function isValidColor(value: string) {
    return /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(value);
}

function resetForm() {
    uploadEpoch += 1;
    form.name = props.variant?.name ?? '';
    form.inside_color_code = props.variant?.inside_color_code ?? '#ffffff';
    form.outside_color_code = props.variant?.outside_color_code ?? '#ffffff';
    form.is_default = props.variant?.is_default ?? props.isOnlyVariant;
    form.active = props.variant?.active ?? true;
    form.example_image_filename = props.variant?.example_image_filename ?? null;
    fieldErrors.name = undefined;
    fieldErrors.inside_color_code = undefined;
    fieldErrors.outside_color_code = undefined;
    imageError.value = null;
}

function exampleImageProblem(file: File): string | null {
    if (!ACCEPTED_IMAGE_TYPES.includes(file.type)) {
        return 'Example image must be a PNG, JPEG, or WebP file.';
    }
    return file.size > MAX_IMAGE_SIZE_BYTES ? 'Example image must be at most 10 MB.' : null;
}

/** A chosen or pasted file goes through the edit dialog first; its "Apply" uploads the result. */
function onExampleImageChosen(files: File[]) {
    const file = files[0];
    if (!file) {
        return;
    }

    imageError.value = exampleImageProblem(file);
    if (imageError.value === null) {
        imageEditSource.value = file;
        imageEditOpen.value = true;
    }
}

function editExampleImage() {
    if (form.example_image_filename) {
        imageEditSource.value = mugVariantExampleImageUrl(form.example_image_filename, 1600);
        imageEditOpen.value = true;
    }
}

/** The edited image is uploaded at once, so the variant can name it. */
async function uploadEditedImage(file: File) {
    imageError.value = exampleImageProblem(file);
    if (imageError.value !== null) {
        return;
    }

    const epoch = uploadEpoch;
    let message = 'Failed to upload the example image.';
    upload.file = file;
    const stored = await upload.post('/admin/mug-variant-example-images', {
        onError: (errors) => (message = Object.values(errors)[0] ?? message),
    });
    if (epoch !== uploadEpoch) {
        return;
    }
    if (stored) {
        form.example_image_filename = stored.filename;
    } else {
        imageError.value = message;
    }
}

useClipboardImagePaste(
    (file) => onExampleImageChosen([file]),
    () => open.value && !upload.processing && !imageEditOpen.value,
);

function removeExampleImage() {
    form.example_image_filename = null;
    imageError.value = null;
}

function validate() {
    fieldErrors.name = undefined;
    fieldErrors.inside_color_code = undefined;
    fieldErrors.outside_color_code = undefined;

    let ok = true;

    if (form.name.trim() === '') {
        fieldErrors.name = 'Name is required.';
        ok = false;
    } else if (form.name.trim().length > MAX_NAME_LENGTH) {
        fieldErrors.name = `Name must be at most ${MAX_NAME_LENGTH} characters.`;
        ok = false;
    }

    if (form.inside_color_code.trim() === '') {
        fieldErrors.inside_color_code = 'Inside color is required.';
        ok = false;
    } else if (form.inside_color_code.trim().length > MAX_COLOR_LENGTH) {
        fieldErrors.inside_color_code = `Inside color must be at most ${MAX_COLOR_LENGTH} characters.`;
        ok = false;
    }

    if (form.outside_color_code.trim() === '') {
        fieldErrors.outside_color_code = 'Outside color is required.';
        ok = false;
    } else if (form.outside_color_code.trim().length > MAX_COLOR_LENGTH) {
        fieldErrors.outside_color_code = `Outside color must be at most ${MAX_COLOR_LENGTH} characters.`;
        ok = false;
    }

    return ok;
}

function saveVariant() {
    if (!validate()) {
        return;
    }

    emit('save', {
        name: form.name.trim(),
        inside_color_code: form.inside_color_code.trim(),
        outside_color_code: form.outside_color_code.trim(),
        is_default: defaultLocked.value ? true : form.is_default,
        active: form.active,
        example_image_filename: form.example_image_filename,
    });
    open.value = false;
}

watch(
    () => open.value,
    (isOpen) => {
        if (isOpen) {
            resetForm();
        }
    },
    { immediate: true },
);
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent @interact-outside.prevent class="w-[calc(100%-2rem)] max-w-xl rounded-xl">
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="saveVariant">
                <FormField label="Name" for="mug-variant-name" :error="fieldErrors.name">
                    <Input
                        id="mug-variant-name"
                        v-model="form.name"
                        type="text"
                        placeholder="e.g. White / Black"
                        :maxlength="MAX_NAME_LENGTH"
                        :aria-invalid="fieldErrors.name ? true : undefined"
                    />
                </FormField>

                <div class="grid gap-5 md:grid-cols-2">
                    <FormField
                        label="Inside color"
                        for="mug-variant-inside-color"
                        :error="fieldErrors.inside_color_code"
                    >
                        <div class="flex items-center gap-2">
                            <ColorInput
                                v-if="isValidColor(form.inside_color_code.trim())"
                                v-model="form.inside_color_code"
                                label="Pick inside color"
                                input-class="size-9 w-9 shrink-0 cursor-pointer border-border bg-background"
                            />
                            <Input
                                id="mug-variant-inside-color"
                                v-model="form.inside_color_code"
                                type="text"
                                placeholder="#ffffff"
                                :maxlength="MAX_COLOR_LENGTH"
                                :aria-invalid="fieldErrors.inside_color_code ? true : undefined"
                            />
                        </div>
                    </FormField>

                    <FormField
                        label="Outside color"
                        for="mug-variant-outside-color"
                        :error="fieldErrors.outside_color_code"
                    >
                        <div class="flex items-center gap-2">
                            <ColorInput
                                v-if="isValidColor(form.outside_color_code.trim())"
                                v-model="form.outside_color_code"
                                label="Pick outside color"
                                input-class="size-9 w-9 shrink-0 cursor-pointer border-border bg-background"
                            />
                            <Input
                                id="mug-variant-outside-color"
                                v-model="form.outside_color_code"
                                type="text"
                                placeholder="#ffffff"
                                :maxlength="MAX_COLOR_LENGTH"
                                :aria-invalid="fieldErrors.outside_color_code ? true : undefined"
                            />
                        </div>
                    </FormField>
                </div>

                <div class="space-y-2 border-t border-border pt-5">
                    <Label for="mug-variant-example-image">Example image</Label>
                    <p class="text-sm text-muted-foreground">
                        Product photo of this variant shown in the shop. PNG, JPEG, or WebP, max 10 MB. You can also
                        paste an image from the clipboard.
                    </p>
                    <div class="flex items-center gap-4">
                        <img
                            v-if="exampleImagePreviewUrl"
                            :src="exampleImagePreviewUrl"
                            alt="Example image preview"
                            class="size-20 shrink-0 rounded-lg border border-border bg-muted/20 object-contain"
                            data-testid="variant-example-image-preview"
                        />
                        <div
                            v-else
                            class="flex size-20 shrink-0 items-center justify-center rounded-lg border border-dashed border-border text-xs text-muted-foreground"
                        >
                            No image
                        </div>
                        <div class="flex flex-wrap items-center gap-2">
                            <FileInput
                                id="mug-variant-example-image"
                                accept="image/png,image/jpeg,image/webp"
                                button-test-id="variant-example-image-upload"
                                input-test-id="variant-example-image-input"
                                reset-on-select
                                size="sm"
                                variant="outline"
                                :disabled="upload.processing"
                                @change="onExampleImageChosen"
                            >
                                {{
                                    upload.processing
                                        ? 'Uploading...'
                                        : form.example_image_filename
                                          ? 'Replace Image'
                                          : 'Upload Image'
                                }}
                            </FileInput>
                            <Button
                                v-if="form.example_image_filename"
                                type="button"
                                variant="outline"
                                size="sm"
                                :disabled="upload.processing"
                                data-testid="variant-example-image-edit"
                                @click="editExampleImage"
                            >
                                Edit
                            </Button>
                            <Button
                                v-if="form.example_image_filename"
                                type="button"
                                variant="outline"
                                size="sm"
                                :disabled="upload.processing"
                                data-testid="variant-example-image-remove"
                                @click="removeExampleImage"
                            >
                                Remove
                            </Button>
                        </div>
                    </div>
                    <p v-if="imageError" class="text-sm text-destructive">{{ imageError }}</p>
                    <AdminImageEditDialog
                        v-model:open="imageEditOpen"
                        :source="imageEditSource"
                        @apply="uploadEditedImage"
                    />
                </div>

                <div class="grid gap-4 md:grid-cols-2">
                    <div class="flex items-center gap-3">
                        <Checkbox id="mug-variant-default" v-model="form.is_default" :disabled="defaultLocked" />
                        <div>
                            <Label for="mug-variant-default">Default variant</Label>
                            <p class="text-sm text-muted-foreground">
                                {{
                                    defaultLocked
                                        ? 'This variant is the default. Mark another variant as default to change it.'
                                        : 'Pre-selected variant in the shop.'
                                }}
                            </p>
                        </div>
                    </div>
                    <div class="flex items-center gap-3">
                        <Checkbox id="mug-variant-active" v-model="form.active" />
                        <div>
                            <Label for="mug-variant-active">Active</Label>
                            <p class="text-sm text-muted-foreground">Visible and selectable in the shop.</p>
                        </div>
                    </div>
                </div>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <Button type="button" variant="outline" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="upload.processing">Save Variant</Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
