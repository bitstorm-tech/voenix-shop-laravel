import { computed, onBeforeUnmount, shallowRef, watch } from 'vue';
import { router, useForm, useHttp } from '@inertiajs/vue3';
import { useAdminPriceForm } from '@/composables/useAdminPriceForm';
import { revealFirstFormError } from '@/lib/formErrors';
import type { CalculatedPrice } from '@/types/price';
import { DEFAULT_IMAGE_MODEL, type EditablePrompt, type ImageModel } from '@/types/prompt';
import type { PromptSubcategory } from '@/types/promptCategory';
import type { PromptSlot, PromptSlotVariant } from '@/types/promptSlot';

export interface AdminPromptEditProps {
    prompt: EditablePrompt | null;
    price: CalculatedPrice | null;
    default_price: CalculatedPrice | null;
    subcategories: PromptSubcategory[];
    slots: PromptSlot[];
    variants: PromptSlotVariant[];
}

export interface AdminPromptFormState {
    title: string;
    prompt_text: string;
    llm: ImageModel;
    example_image_filename: string | null;
    prompt_category_id: number | null;
    prompt_subcategory_id: number | null;
    active: boolean;
    archived: boolean;
    prompt_slot_variant_ids: number[];
}

/** The keys are the request fields, because that is how a refused write reports its problems. */
export type AdminPromptFieldErrors = Partial<Record<keyof AdminPromptFormState, string>>;

export const PROMPT_TITLE_MAX_LENGTH = 255;

const PROMPT_FIELDS = [
    'title',
    'prompt_text',
    'llm',
    'example_image_filename',
    'prompt_category_id',
    'prompt_subcategory_id',
    'active',
    'archived',
    'prompt_slot_variant_ids',
] as const satisfies readonly (keyof AdminPromptFormState)[];

export function useAdminPromptEdit(props: AdminPromptEditProps, listQuery: string) {
    const price = useAdminPriceForm({ persistence: 'required' });
    const isCreate = props.prompt === null;
    const listUrl = `/admin/prompts${listQuery}`;

    const form = useForm<AdminPromptFormState>({
        title: props.prompt?.title ?? '',
        prompt_text: props.prompt?.prompt_text ?? '',
        llm: props.prompt?.llm ?? DEFAULT_IMAGE_MODEL,
        example_image_filename: props.prompt?.example_image_filename ?? null,
        prompt_category_id: props.prompt?.prompt_category_id ?? null,
        prompt_subcategory_id: props.prompt?.prompt_subcategory_id ?? null,
        active: props.prompt?.active ?? true,
        archived: props.prompt?.archived ?? false,
        prompt_slot_variant_ids: props.prompt?.prompt_slot_variants.map((variant) => variant.id) ?? [],
    });
    const upload = useHttp<{ file: File | null }, { filename: string }>({ file: null });
    const saveError = shallowRef<string | null>(null);
    const isUploadingImage = shallowRef(false);
    const imageSelectionDirty = shallowRef(false);

    price.initialize(props.price, props.default_price);

    const fieldErrors = computed<AdminPromptFieldErrors>(() => {
        const errors: AdminPromptFieldErrors = {};
        for (const [key, message] of Object.entries(form.errors as Record<string, string>)) {
            const field = PROMPT_FIELDS.find((name) => key === name || key.startsWith(`${name}.`));
            if (field) {
                errors[field] ??= message;
            }
        }
        return errors;
    });

    const isDirty = computed(() => imageSelectionDirty.value || form.isDirty || price.isDirty.value);

    const filteredSubcategories = computed(() =>
        props.subcategories.filter((subcategory) => subcategory.prompt_category_id === form.prompt_category_id),
    );

    // Mirrors the composition the image generation uses: the prompt text, then the variants in slot order.
    const fullPromptText = computed(() => {
        const selectedIds = new Set(form.prompt_slot_variant_ids);
        const positions = new Map(props.slots.map((slotItem) => [slotItem.id, slotItem.position]));
        const slotPrompts = props.variants
            .filter((variant) => selectedIds.has(variant.id) && variant.prompt.trim() !== '')
            .slice()
            .sort(
                (left, right) =>
                    (positions.get(left.prompt_slot_id) ?? Number.MAX_SAFE_INTEGER) -
                        (positions.get(right.prompt_slot_id) ?? Number.MAX_SAFE_INTEGER) ||
                    left.prompt_slot_id - right.prompt_slot_id ||
                    left.name.localeCompare(right.name) ||
                    left.id - right.id,
            )
            .map((variant) => variant.prompt.trim());

        return [form.prompt_text.trim(), ...slotPrompts].filter((part) => part !== '').join('\n\n');
    });

    const canCopyFullPrompt = computed(() => fullPromptText.value !== '');

    async function copyFullPrompt() {
        if (!canCopyFullPrompt.value) {
            return;
        }

        try {
            await navigator.clipboard.writeText(fullPromptText.value);
            router.flash('toast', 'The complete prompt including all selected slots was copied to the clipboard.');
        } catch {
            router.flash('toast', 'The prompt could not be copied to the clipboard.');
        }
    }

    const isSaveBlocked = computed(
        () =>
            form.processing ||
            isUploadingImage.value ||
            price.isCalculating.value ||
            (price.isCalculationPending.value && price.inputError.value === null) ||
            price.setupError.value !== null,
    );

    function clearFieldError(...fields: (keyof AdminPromptFormState)[]) {
        form.clearErrors(...fields);
        saveError.value = null;
    }

    function setTitle(value: string) {
        form.title = value;
        clearFieldError('title');
    }

    function setPromptText(value: string) {
        form.prompt_text = value;
        clearFieldError('prompt_text');
    }

    function setLlm(value: ImageModel) {
        form.llm = value;
        clearFieldError('llm');
    }

    /** `null` removes the image; there is no separate remove call. */
    function setExampleImageFilename(value: string | null) {
        form.example_image_filename = value;
        imageSelectionDirty.value = true;
        clearFieldError('example_image_filename');
    }

    function markExampleImageSelectionDirty() {
        imageSelectionDirty.value = true;
        saveError.value = null;
    }

    function setCategoryId(value: number | null) {
        form.prompt_category_id = value;
        if (
            form.prompt_subcategory_id !== null &&
            !filteredSubcategories.value.some((subcategory) => subcategory.id === form.prompt_subcategory_id)
        ) {
            form.prompt_subcategory_id = null;
        }
        clearFieldError('prompt_category_id', 'prompt_subcategory_id');
    }

    function setSubcategoryId(value: number | null) {
        form.prompt_subcategory_id = value;
        clearFieldError('prompt_subcategory_id');
    }

    function setActive(value: boolean) {
        form.active = value;
        saveError.value = null;
    }

    function setArchived(value: boolean) {
        form.archived = value;
        saveError.value = null;
    }

    function setSlotVariantIds(value: number[]) {
        form.prompt_slot_variant_ids = [...value];
        clearFieldError('prompt_slot_variant_ids');
    }

    async function uploadExampleImage(file: File): Promise<string> {
        let message = 'Failed to upload the example image.';
        upload.file = file;
        const stored = await upload.post('/admin/prompt-example-images', {
            onError: (errors) => (message = Object.values(errors)[0] ?? message),
        });
        if (!stored) {
            throw new Error(message);
        }
        return stored.filename;
    }

    function validatePrompt() {
        form.clearErrors();
        let valid = true;

        if (form.title.trim() === '') {
            form.setError('title', 'Title is required.');
            valid = false;
        } else if (form.title.trim().length > PROMPT_TITLE_MAX_LENGTH) {
            form.setError('title', `Title must be at most ${PROMPT_TITLE_MAX_LENGTH} characters.`);
            valid = false;
        }
        if (form.prompt_text.trim() === '') {
            form.setError('prompt_text', 'Prompt text is required.');
            valid = false;
        }
        if (form.prompt_category_id === null) {
            form.setError('prompt_category_id', 'Category is required.');
            valid = false;
        }
        if (
            form.prompt_subcategory_id !== null &&
            !filteredSubcategories.value.some((subcategory) => subcategory.id === form.prompt_subcategory_id)
        ) {
            form.setError('prompt_subcategory_id', 'Subcategory must belong to the selected Category.');
            valid = false;
        }

        return valid;
    }

    // A refused price has no input on the prompt form, so its messages go into the summary above it...
    function priceErrorSummary(errors: Record<string, string>) {
        const messages = Object.entries(errors)
            .filter(([key]) => !PROMPT_FIELDS.some((field) => key === field || key.startsWith(`${field}.`)))
            .map(([, message]) => message);
        return messages.length > 0 ? messages.join(' ') : null;
    }

    async function save() {
        if (isSaveBlocked.value) {
            if (price.setupError.value !== null) {
                await revealFirstFormError();
            }
            return;
        }

        saveError.value = null;
        // The prompt and the price are checked together, so every problem shows up at once...
        const isPromptValid = validatePrompt();
        const isPriceValid = price.validateForSave();
        const pricePayload = price.getSavePayload();
        if (!isPromptValid || !isPriceValid || pricePayload === undefined) {
            await revealFirstFormError();
            return;
        }

        form.transform((data) => ({
            ...data,
            prompt_slot_variant_ids: [...new Set(data.prompt_slot_variant_ids)],
            price: pricePayload,
        })).submit(isCreate ? 'post' : 'put', isCreate ? listUrl : `/admin/prompts/${props.prompt?.id}${listQuery}`, {
            onSuccess: clearDirtyProtection,
            onError: async (errors) => {
                saveError.value = priceErrorSummary(errors);
                await revealFirstFormError();
            },
        });
    }

    function cancel() {
        router.visit(listUrl);
    }

    function clearDirtyProtection() {
        form.defaults();
        imageSelectionDirty.value = false;
        price.markClean();
    }

    function onBeforeUnload(event: BeforeUnloadEvent) {
        if (!isDirty.value) {
            return;
        }

        event.preventDefault();
        event.returnValue = '';
    }

    watch(
        isDirty,
        (dirty) => {
            if (dirty) {
                window.addEventListener('beforeunload', onBeforeUnload);
            } else {
                window.removeEventListener('beforeunload', onBeforeUnload);
            }
        },
        { flush: 'sync' },
    );

    // Only a GET leaves the page: the save itself and the price calculation must pass...
    const removeNavigationGuard = router.on('before', (event) => {
        if (event.detail.visit.method !== 'get' || !isDirty.value) {
            return;
        }

        return window.confirm('You have unsaved Prompt or Price changes. Leave this page and discard them?');
    });

    onBeforeUnmount(() => {
        removeNavigationGuard();
        window.removeEventListener('beforeunload', onBeforeUnload);
    });

    return {
        form,
        isCreate,
        listUrl,
        fieldErrors,
        saveError,
        isUploadingImage,
        price,
        isDirty,
        isSaveBlocked,
        canCopyFullPrompt,
        copyFullPrompt,
        save,
        cancel,
        uploadExampleImage,
        setUploadingImage: (value: boolean) => {
            isUploadingImage.value = value;
        },
        setTitle,
        setPromptText,
        setLlm,
        markExampleImageSelectionDirty,
        setExampleImageFilename,
        setCategoryId,
        setSubcategoryId,
        setActive,
        setArchived,
        setSlotVariantIds,
    };
}

export type AdminPromptEditController = ReturnType<typeof useAdminPromptEdit>;
