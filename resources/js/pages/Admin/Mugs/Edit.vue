<script setup lang="ts">
import { computed, reactive, ref, shallowRef } from 'vue';
import { Link, useForm, usePage } from '@inertiajs/vue3';
import { ArrowLeft, Pencil, Plus, Trash2 } from 'lucide-vue-next';
import AdminMugVariantDialog from '@/components/admin/mugs/AdminMugVariantDialog.vue';
import AdminPriceEditor from '@/components/admin/pricing/AdminPriceEditor.vue';
import AdminEditorSummary, { type EditorSummaryFact } from '@/components/admin/shared/AdminEditorSummary.vue';
import AdminFormSection from '@/components/admin/shared/AdminFormSection.vue';
import AdminFormSectionNav from '@/components/admin/shared/AdminFormSectionNav.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { Textarea } from '@/components/ui/textarea';
import { useAdminPriceForm } from '@/composables/useAdminPriceForm';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatCents } from '@/lib/adminPrice';
import { revealFirstFormError } from '@/lib/formErrors';
import { mugVariantExampleImageUrl } from '@/lib/mugVariantExampleImage';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { EditableMug, MugVariantFormValue } from '@/types/mug';
import type { CalculatedPrice } from '@/types/price';
import type { Supplier } from '@/types/supplier';
import type { Vat } from '@/types/vat';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    mug: EditableMug | null;
    price: CalculatedPrice | null;
    default_price: CalculatedPrice | null;
    categories: ArticleCategory[];
    subcategories: ArticleSubcategory[];
    suppliers: Supplier[];
    vats: Vat[];
}>();

/**
 * The sections of the page, in the order an operator works through them, for the jump list beside
 * the form. The *Active* switch sits in the header: it is the one decision the whole page leads up
 * to, and the summary next to it shows whether the page is ready for it.
 */
const SECTIONS = [
    { id: 'section-general', label: 'General' },
    { id: 'section-details', label: 'Details' },
    { id: 'section-variants', label: 'Variants' },
    { id: 'section-price', label: 'Price' },
];

/** The value a select shows while nothing is picked; a select cannot hold `null`. */
const NONE_VALUE = 'none';

interface EditorVariant extends MugVariantFormValue {
    key: number;
    id: number | null;
}

/**
 * The messages the form shows on its own inputs. The keys are the request fields, because that is
 * how a refused write reports its problems.
 */
const FIELD_ERROR_KEYS = [
    'name',
    'description_short',
    'description_long',
    'active',
    'article_category_id',
    'article_subcategory_id',
    'supplier_id',
    'supplier_article_name',
    'supplier_article_number',
    'height_mm',
    'diameter_mm',
    'print_template_width_mm',
    'print_template_height_mm',
    'filling_quantity',
    'dishwasher_safe',
    'document_format_width_mm',
    'document_format_height_mm',
    'document_format_margin_bottom_mm',
    'mug_variants',
    'price',
] as const;

type FieldErrorKey = (typeof FIELD_ERROR_KEYS)[number];

const DETAIL_FIELDS = [
    ['height_mm', 'Height'],
    ['diameter_mm', 'Diameter'],
    ['print_template_width_mm', 'Print template width'],
    ['print_template_height_mm', 'Print template height'],
    ['document_format_width_mm', 'Document format width'],
    ['document_format_height_mm', 'Document format height'],
] as const;

const page = usePage();
// The list's filters travel along in the query string, so saving or deleting returns to them.
const listQuery = new URL(page.url, window.location.origin).search;
const listUrl = `/admin/mugs${listQuery}`;
const isEditMode = props.mug !== null;

const articlePrice = useAdminPriceForm({ persistence: 'optional' });
articlePrice.initialize(props.price, props.default_price);

const general = reactive({
    name: props.mug?.name ?? '',
    description_short: props.mug?.description_short ?? '',
    description_long: props.mug?.description_long ?? '',
    active: props.mug?.active ?? false,
    article_category_id: props.mug?.article_category_id ?? null,
    article_subcategory_id: props.mug?.article_subcategory_id ?? null,
    supplier_id: props.mug?.supplier_id ?? null,
    supplier_article_name: props.mug?.supplier_article_name ?? '',
    supplier_article_number: props.mug?.supplier_article_number ?? '',
});

const details = reactive({
    height_mm: props.mug?.height_mm?.toString() ?? '',
    diameter_mm: props.mug?.diameter_mm?.toString() ?? '',
    print_template_width_mm: props.mug?.print_template_width_mm?.toString() ?? '',
    print_template_height_mm: props.mug?.print_template_height_mm?.toString() ?? '',
    filling_quantity: props.mug?.filling_quantity ?? '',
    dishwasher_safe: props.mug?.dishwasher_safe ?? true,
    document_format_width_mm: props.mug?.document_format_width_mm?.toString() ?? '',
    document_format_height_mm: props.mug?.document_format_height_mm?.toString() ?? '',
    document_format_margin_bottom_mm: props.mug?.document_format_margin_bottom_mm?.toString() ?? '',
});

const hasMugDetailsInput = computed(() =>
    [
        details.height_mm,
        details.diameter_mm,
        details.print_template_width_mm,
        details.print_template_height_mm,
        details.filling_quantity,
        details.document_format_width_mm,
        details.document_format_height_mm,
        details.document_format_margin_bottom_mm,
    ].some((value) => String(value).trim() !== ''),
);

let variantKeySequence = 0;
const variants = ref<EditorVariant[]>(
    (props.mug?.mug_variants ?? []).map((variant) => ({
        key: nextVariantKey(),
        id: variant.id,
        name: variant.name,
        inside_color_code: variant.inside_color_code,
        outside_color_code: variant.outside_color_code,
        is_default: variant.is_default,
        active: variant.active,
        example_image_filename: variant.example_image_filename,
    })),
);
const fieldErrors = reactive<Partial<Record<FieldErrorKey, string>>>({});
/** Server messages of a single submitted variant, keyed by its index in `mug_variants`. */
const variantErrors = ref<Record<number, string>>({});
const generalError = shallowRef<string | null>(null);
const isVariantDialogOpen = shallowRef(false);
const editingVariantKey = shallowRef<number | null>(null);
const isDeleteDialogOpen = shallowRef(false);

const submission = useForm({});
const deletion = useForm({});

const filteredSubcategories = computed(() =>
    props.subcategories.filter((subcategory) => subcategory.article_category_id === general.article_category_id),
);

// A select speaks strings and has no empty value of its own, so `none` stands for `null`.
const categorySelectValue = computed({
    get: () => general.article_category_id?.toString() ?? NONE_VALUE,
    set: (value: string) => {
        general.article_category_id = value === NONE_VALUE ? null : Number(value);
        if (
            general.article_subcategory_id !== null &&
            !filteredSubcategories.value.some((subcategory) => subcategory.id === general.article_subcategory_id)
        ) {
            general.article_subcategory_id = null;
        }
    },
});

const subcategorySelectValue = computed({
    get: () => general.article_subcategory_id?.toString() ?? NONE_VALUE,
    set: (value: string) => {
        general.article_subcategory_id = value === NONE_VALUE ? null : Number(value);
    },
});

const supplierSelectValue = computed({
    get: () => general.supplier_id?.toString() ?? NONE_VALUE,
    set: (value: string) => {
        general.supplier_id = value === NONE_VALUE ? null : Number(value);
    },
});

const pageTitle = computed(() => {
    if (!isEditMode) {
        return 'New Article';
    }

    const name = general.name.trim();
    return name === '' ? 'Edit Article' : `Edit Article (${name})`;
});

/** What a reader wants to know before scrolling: where the mug is sorted, what it costs, who supplies it. */
const summaryFacts = computed<EditorSummaryFact[]>(() => {
    const category = props.categories.find((entry) => entry.id === general.article_category_id);
    const supplier = props.suppliers.find((entry) => entry.id === general.supplier_id);
    const price = articlePrice.lastCalculatedPrice.value;
    const activeVariantCount = variants.value.filter((variant) => variant.active).length;

    return [
        { label: 'Category', value: category?.name ?? null },
        { label: 'Price', value: price ? `${formatCents(price.sales_total.gross)} EUR` : null },
        { label: 'Supplier', value: supplier?.name ?? null },
        {
            label: 'Variants',
            value: variants.value.length === 0 ? null : `${activeVariantCount} of ${variants.value.length} active`,
        },
    ];
});

const editingVariant = computed(() => {
    if (editingVariantKey.value === null) {
        return null;
    }

    return variants.value.find((variant) => variant.key === editingVariantKey.value) ?? null;
});

const variantDialogLocksDefault = computed(() => {
    if (editingVariantKey.value === null) {
        return variants.value.length === 0;
    }

    return variants.value.length === 1;
});

function isValidColor(value: string) {
    return /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(value);
}

function nextVariantKey() {
    variantKeySequence += 1;
    return variantKeySequence;
}

function optionalText(value: string): string | null {
    const trimmedValue = value.trim();
    return trimmedValue === '' ? null : trimmedValue;
}

function clearErrors() {
    for (const key of FIELD_ERROR_KEYS) {
        fieldErrors[key] = undefined;
    }
    variantErrors.value = {};
    generalError.value = null;
}

/**
 * Shows a refused write where it belongs: on an input, on a variant row, or, for a field the form
 * has no input for, such as a price input the price editor calculated, in the alert above the form.
 */
function applySaveErrors(errors: Record<string, string>) {
    clearErrors();
    const other: string[] = [];

    for (const [path, message] of Object.entries(errors)) {
        const variant = /^mug_variants\.(\d+)\./.exec(path);
        if (variant) {
            variantErrors.value[Number(variant[1])] ??= message;
            continue;
        }

        const field = path.startsWith('price.') ? 'price' : path;
        if ((FIELD_ERROR_KEYS as readonly string[]).includes(field)) {
            fieldErrors[field as FieldErrorKey] ??= message;
        } else {
            other.push(message);
        }
    }

    generalError.value = other.length > 0 ? other.join(' ') : null;
}

function parseRequiredPositiveInt(value: string | number): number | null {
    const trimmedValue = String(value).trim();
    if (trimmedValue === '') {
        return null;
    }

    const parsedValue = Number(trimmedValue);
    return Number.isInteger(parsedValue) && parsedValue > 0 ? parsedValue : null;
}

function validate(): boolean {
    clearErrors();

    if (general.name.trim() === '') {
        fieldErrors.name = 'Name is required.';
    }

    if (general.description_short.trim() === '') {
        fieldErrors.description_short = 'Short description is required.';
    }

    if (general.description_long.trim() === '') {
        fieldErrors.description_long = 'Long description is required.';
    }

    // The database refuses an active mug without a category, so the form does not let a user get
    // there. An inactive mug may stay unsorted.
    if (general.active && general.article_category_id === null) {
        fieldErrors.article_category_id = 'An active article requires a category.';
    }

    if (hasMugDetailsInput.value || general.active) {
        for (const [field, label] of DETAIL_FIELDS) {
            if (parseRequiredPositiveInt(details[field]) === null) {
                fieldErrors[field] = `${label} must be a positive whole number.`;
            }
        }

        // 0 mm is a real margin, so this one is not run through parseRequiredPositiveInt.
        const margin = String(details.document_format_margin_bottom_mm).trim();
        if (margin === '' || !Number.isInteger(Number(margin)) || Number(margin) < 0) {
            fieldErrors.document_format_margin_bottom_mm =
                'Document format margin bottom must be a whole number of zero or more.';
        }
    }

    if (general.active && !variants.value.some((variant) => variant.active)) {
        fieldErrors.mug_variants = 'An active article requires at least one active variant.';
    } else if (variants.value.filter((variant) => variant.is_default).length > 1) {
        // A partial unique index in the database allows one default per mug. The dialog keeps the flag
        // exclusive while editing; this is the guard for the state that reaches the save.
        fieldErrors.mug_variants = 'At most one variant may be the default.';
    }

    return FIELD_ERROR_KEYS.every((key) => fieldErrors[key] === undefined);
}

function buildPayload() {
    const withDetails = hasMugDetailsInput.value;
    const detail = (value: string | number) => (withDetails ? Number(value) : null);

    return {
        name: general.name.trim(),
        description_short: general.description_short.trim(),
        description_long: general.description_long.trim(),
        active: general.active,
        article_category_id: general.article_category_id,
        article_subcategory_id: general.article_subcategory_id,
        supplier_id: general.supplier_id,
        supplier_article_name: optionalText(general.supplier_article_name),
        supplier_article_number: optionalText(general.supplier_article_number),
        print_aspect_ratio: props.mug?.print_aspect_ratio ?? '16:9',
        height_mm: detail(details.height_mm),
        diameter_mm: detail(details.diameter_mm),
        print_template_width_mm: detail(details.print_template_width_mm),
        print_template_height_mm: detail(details.print_template_height_mm),
        filling_quantity: withDetails ? optionalText(details.filling_quantity) : null,
        dishwasher_safe: withDetails ? details.dishwasher_safe : null,
        document_format_width_mm: detail(details.document_format_width_mm),
        document_format_height_mm: detail(details.document_format_height_mm),
        document_format_margin_bottom_mm: detail(details.document_format_margin_bottom_mm),
        mug_variants: variants.value.map(({ key: _key, ...variant }) => variant),
        // An omitted price keeps the one the mug has.
        price: articlePrice.getSavePayload(),
    };
}

async function saveArticle() {
    if (submission.processing) {
        return;
    }

    // The form rules and the price are checked together, so every problem shows up at once instead
    // of one after the other on repeated saves.
    const isFormValid = validate();

    if (articlePrice.isCalculationPending.value && articlePrice.error.value === null) {
        await articlePrice.calculateNow();
    }

    const isPriceValid = articlePrice.validateForSave();

    if (!isFormValid || !isPriceValid) {
        await revealFirstFormError();
        return;
    }

    const payload = buildPayload();

    // An active mug needs a price row. An untouched price form sends nothing, so the rule is checked here.
    if (payload.active && payload.price === undefined && !articlePrice.hasExistingPrice.value) {
        fieldErrors.price = 'An active article requires a price.';
        await revealFirstFormError();
        return;
    }

    submission
        .transform(() => payload)
        .submit(isEditMode ? 'put' : 'post', isEditMode ? `/admin/mugs/${props.mug?.id}${listQuery}` : listUrl, {
            preserveScroll: true,
            onError: async (errors) => {
                applySaveErrors(errors);
                await revealFirstFormError();
            },
        });
}

function deleteCurrentArticle() {
    deletion.delete(`/admin/mugs/${props.mug?.id}${listQuery}`, {
        onError: () => (isDeleteDialogOpen.value = false),
    });
}

function openCreateVariantDialog() {
    editingVariantKey.value = null;
    isVariantDialogOpen.value = true;
}

function openEditVariantDialog(variant: EditorVariant) {
    editingVariantKey.value = variant.key;
    isVariantDialogOpen.value = true;
}

function ensureSingleDefault(preferredKey: number | null) {
    const defaults = variants.value.filter((variant) => variant.is_default);
    if (defaults.length === 1) {
        return;
    }

    if (defaults.length > 1) {
        for (const variant of variants.value) {
            variant.is_default = preferredKey !== null && variant.key === preferredKey;
        }
    }

    const firstVariant = variants.value[0];
    if (firstVariant && !variants.value.some((variant) => variant.is_default)) {
        firstVariant.is_default = true;
    }
}

function saveVariant(payload: MugVariantFormValue) {
    if (editingVariantKey.value === null) {
        const newVariant: EditorVariant = {
            key: nextVariantKey(),
            id: null,
            ...payload,
        };
        variants.value = [...variants.value, newVariant];
        ensureSingleDefault(payload.is_default ? newVariant.key : null);
        return;
    }

    const variant = variants.value.find((entry) => entry.key === editingVariantKey.value);
    if (!variant) {
        return;
    }

    Object.assign(variant, payload);
    ensureSingleDefault(payload.is_default ? variant.key : null);
}

function removeVariant(variant: EditorVariant) {
    variants.value = variants.value.filter((entry) => entry.key !== variant.key);
    ensureSingleDefault(null);
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader :title="pageTitle">
            <template #summary>
                <AdminEditorSummary :facts="summaryFacts">
                    <div class="flex items-center gap-2">
                        <Checkbox id="article-active" v-model="general.active" />
                        <Label for="article-active" class="font-medium">Active</Label>
                        <Badge :variant="general.active ? 'success' : 'muted'" data-testid="active-badge">
                            {{ general.active ? 'Visible in shop' : 'Not in shop' }}
                        </Badge>
                    </div>
                </AdminEditorSummary>
                <p v-if="fieldErrors.active" class="text-sm text-destructive" data-form-error>
                    {{ fieldErrors.active }}
                </p>
                <p v-else class="text-xs text-muted-foreground">
                    An active mug needs a category, a price, complete mug details, and at least one active variant.
                </p>
            </template>
            <template #actions>
                <Button as-child variant="outline" size="sm" class="self-start">
                    <Link :href="listUrl">
                        <ArrowLeft class="size-4" />
                        Back to Articles
                    </Link>
                </Button>
            </template>
        </AdminPageHeader>

        <div class="lg:grid lg:grid-cols-[minmax(0,1fr)_10rem] lg:items-start lg:gap-8">
            <form class="min-w-0 max-w-5xl space-y-4" @submit.prevent="saveArticle">
                <Alert v-if="generalError" variant="destructive" data-form-error>
                    {{ generalError }}
                </Alert>

                <AdminFormSection
                    id="section-general"
                    title="General"
                    description="What the shop shows about this mug, where it is sorted, and who supplies it."
                >
                    <FormField label="Name" for="article-name" :error="fieldErrors.name">
                        <Input
                            id="article-name"
                            v-model="general.name"
                            type="text"
                            placeholder="Article name"
                            :aria-invalid="fieldErrors.name ? true : undefined"
                        />
                    </FormField>

                    <FormField
                        label="Short description"
                        for="article-description-short"
                        :error="fieldErrors.description_short"
                    >
                        <Textarea
                            id="article-description-short"
                            v-model="general.description_short"
                            rows="2"
                            placeholder="Short description shown in listings"
                            :aria-invalid="fieldErrors.description_short ? true : undefined"
                        />
                    </FormField>

                    <FormField
                        label="Long description"
                        for="article-description-long"
                        :error="fieldErrors.description_long"
                    >
                        <Textarea
                            id="article-description-long"
                            v-model="general.description_long"
                            rows="5"
                            placeholder="Detailed product description"
                            :aria-invalid="fieldErrors.description_long ? true : undefined"
                        />
                    </FormField>

                    <div class="grid gap-4 md:grid-cols-2">
                        <FormField label="Category" for="article-category" :error="fieldErrors.article_category_id">
                            <Select v-model="categorySelectValue">
                                <SelectTrigger id="article-category">
                                    <SelectValue placeholder="Select category" />
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectItem :value="NONE_VALUE">No category</SelectItem>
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

                        <FormField
                            label="Subcategory"
                            for="article-subcategory"
                            :error="fieldErrors.article_subcategory_id"
                            :hint="general.article_category_id === null ? 'Select a category first.' : undefined"
                        >
                            <Select v-model="subcategorySelectValue" :disabled="general.article_category_id === null">
                                <SelectTrigger id="article-subcategory">
                                    <SelectValue placeholder="Select subcategory" />
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectItem :value="NONE_VALUE">No subcategory</SelectItem>
                                    <SelectItem
                                        v-for="subcategory in filteredSubcategories"
                                        :key="subcategory.id"
                                        :value="subcategory.id.toString()"
                                    >
                                        {{ subcategory.name }}{{ subcategory.active ? '' : ' (Inactive)' }}
                                    </SelectItem>
                                </SelectContent>
                            </Select>
                        </FormField>
                    </div>

                    <fieldset class="space-y-4 border-t border-border pt-5">
                        <legend class="text-base font-semibold text-foreground">Supplier</legend>
                        <div class="grid gap-4 md:grid-cols-3">
                            <FormField label="Supplier" for="article-supplier" :error="fieldErrors.supplier_id">
                                <Select v-model="supplierSelectValue">
                                    <SelectTrigger id="article-supplier">
                                        <SelectValue placeholder="Select supplier" />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectItem :value="NONE_VALUE">No supplier</SelectItem>
                                        <SelectItem
                                            v-for="supplier in suppliers"
                                            :key="supplier.id"
                                            :value="supplier.id.toString()"
                                        >
                                            {{ supplier.name }}
                                        </SelectItem>
                                    </SelectContent>
                                </Select>
                            </FormField>
                            <FormField
                                label="Supplier article name"
                                for="article-supplier-article-name"
                                :error="fieldErrors.supplier_article_name"
                            >
                                <Input
                                    id="article-supplier-article-name"
                                    v-model="general.supplier_article_name"
                                    type="text"
                                    :aria-invalid="fieldErrors.supplier_article_name ? true : undefined"
                                />
                            </FormField>
                            <FormField
                                label="Supplier article number"
                                for="article-supplier-article-number"
                                :error="fieldErrors.supplier_article_number"
                            >
                                <Input
                                    id="article-supplier-article-number"
                                    v-model="general.supplier_article_number"
                                    type="text"
                                    :aria-invalid="fieldErrors.supplier_article_number ? true : undefined"
                                />
                            </FormField>
                        </div>
                    </fieldset>
                </AdminFormSection>

                <AdminFormSection
                    id="section-details"
                    title="Details"
                    description="Physical mug characteristics. Required before the article can be set active."
                >
                    <div class="space-y-5">
                        <div class="grid gap-4 md:grid-cols-2">
                            <FormField label="Height (mm)" for="article-height" :error="fieldErrors.height_mm">
                                <Input
                                    id="article-height"
                                    v-model="details.height_mm"
                                    type="number"
                                    inputmode="numeric"
                                    min="1"
                                    step="1"
                                    placeholder="e.g. 95"
                                    :aria-invalid="fieldErrors.height_mm ? true : undefined"
                                />
                            </FormField>
                            <FormField label="Diameter (mm)" for="article-diameter" :error="fieldErrors.diameter_mm">
                                <Input
                                    id="article-diameter"
                                    v-model="details.diameter_mm"
                                    type="number"
                                    inputmode="numeric"
                                    min="1"
                                    step="1"
                                    placeholder="e.g. 82"
                                    :aria-invalid="fieldErrors.diameter_mm ? true : undefined"
                                />
                            </FormField>
                            <FormField
                                label="Print template width (mm)"
                                for="article-print-template-width"
                                :error="fieldErrors.print_template_width_mm"
                            >
                                <Input
                                    id="article-print-template-width"
                                    v-model="details.print_template_width_mm"
                                    type="number"
                                    inputmode="numeric"
                                    min="1"
                                    step="1"
                                    placeholder="e.g. 200"
                                    :aria-invalid="fieldErrors.print_template_width_mm ? true : undefined"
                                />
                            </FormField>
                            <FormField
                                label="Print template height (mm)"
                                for="article-print-template-height"
                                :error="fieldErrors.print_template_height_mm"
                            >
                                <Input
                                    id="article-print-template-height"
                                    v-model="details.print_template_height_mm"
                                    type="number"
                                    inputmode="numeric"
                                    min="1"
                                    step="1"
                                    placeholder="e.g. 90"
                                    :aria-invalid="fieldErrors.print_template_height_mm ? true : undefined"
                                />
                            </FormField>
                            <FormField
                                label="Filling quantity"
                                for="article-filling-quantity"
                                :error="fieldErrors.filling_quantity"
                            >
                                <Input
                                    id="article-filling-quantity"
                                    v-model="details.filling_quantity"
                                    type="text"
                                    placeholder="e.g. 325ml"
                                    :aria-invalid="fieldErrors.filling_quantity ? true : undefined"
                                />
                            </FormField>
                            <div class="space-y-2 md:pt-7">
                                <div class="flex items-center gap-3">
                                    <Checkbox id="article-dishwasher-safe" v-model="details.dishwasher_safe" />
                                    <Label for="article-dishwasher-safe">Dishwasher safe</Label>
                                </div>
                                <p v-if="fieldErrors.dishwasher_safe" class="text-sm text-destructive" data-form-error>
                                    {{ fieldErrors.dishwasher_safe }}
                                </p>
                            </div>
                        </div>

                        <fieldset class="space-y-4 border-t border-border pt-5">
                            <legend class="text-base font-semibold text-foreground">Document format</legend>
                            <div class="grid gap-4 md:grid-cols-3">
                                <FormField
                                    label="Width (mm)"
                                    for="article-document-width"
                                    :error="fieldErrors.document_format_width_mm"
                                >
                                    <Input
                                        id="article-document-width"
                                        v-model="details.document_format_width_mm"
                                        type="number"
                                        inputmode="numeric"
                                        min="1"
                                        step="1"
                                        :aria-invalid="fieldErrors.document_format_width_mm ? true : undefined"
                                    />
                                </FormField>
                                <FormField
                                    label="Height (mm)"
                                    for="article-document-height"
                                    :error="fieldErrors.document_format_height_mm"
                                >
                                    <Input
                                        id="article-document-height"
                                        v-model="details.document_format_height_mm"
                                        type="number"
                                        inputmode="numeric"
                                        min="1"
                                        step="1"
                                        :aria-invalid="fieldErrors.document_format_height_mm ? true : undefined"
                                    />
                                </FormField>
                                <FormField
                                    label="Margin bottom (mm)"
                                    for="article-document-margin-bottom"
                                    :error="fieldErrors.document_format_margin_bottom_mm"
                                >
                                    <Input
                                        id="article-document-margin-bottom"
                                        v-model="details.document_format_margin_bottom_mm"
                                        type="number"
                                        inputmode="numeric"
                                        min="0"
                                        step="1"
                                        :aria-invalid="fieldErrors.document_format_margin_bottom_mm ? true : undefined"
                                    />
                                </FormField>
                            </div>
                        </fieldset>
                    </div>
                </AdminFormSection>

                <AdminFormSection
                    id="section-variants"
                    title="Variants"
                    description="Color variants of this article. Exactly one variant is the default."
                >
                    <Alert v-if="fieldErrors.mug_variants" variant="destructive" data-form-error>
                        {{ fieldErrors.mug_variants }}
                    </Alert>

                    <div class="flex sm:justify-end">
                        <Button type="button" size="sm" @click="openCreateVariantDialog">
                            <Plus class="size-4" />
                            Add Variant
                        </Button>
                    </div>

                    <div
                        v-if="variants.length === 0"
                        class="rounded-lg border border-border bg-muted/10 px-4 py-12 text-center text-sm text-muted-foreground"
                    >
                        No variants yet. Add the first color variant of this article.
                    </div>

                    <div v-else class="overflow-hidden rounded-lg border border-border">
                        <div class="overflow-x-auto">
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>Image</TableHead>
                                        <TableHead>Name</TableHead>
                                        <TableHead>Inside</TableHead>
                                        <TableHead>Outside</TableHead>
                                        <TableHead>Default</TableHead>
                                        <TableHead>Status</TableHead>
                                        <TableHead class="text-right">Actions</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    <TableRow v-for="(variant, index) in variants" :key="variant.key">
                                        <TableCell class="whitespace-nowrap">
                                            <img
                                                v-if="variant.example_image_filename"
                                                :src="mugVariantExampleImageUrl(variant.example_image_filename, 200)"
                                                :alt="`Example image of ${variant.name}`"
                                                class="size-10 rounded-md border border-border bg-muted/20 object-contain"
                                                data-testid="variant-example-image-thumbnail"
                                            />
                                            <span v-else class="text-muted-foreground">—</span>
                                        </TableCell>
                                        <TableCell class="min-w-32 font-medium text-foreground">
                                            {{ variant.name }}
                                            <p
                                                v-if="variantErrors[index]"
                                                class="text-sm font-normal text-destructive"
                                                data-testid="variant-field-error"
                                                data-form-error
                                            >
                                                {{ variantErrors[index] }}
                                            </p>
                                        </TableCell>
                                        <TableCell class="whitespace-nowrap text-muted-foreground">
                                            <span class="inline-flex items-center gap-2">
                                                <span
                                                    v-if="isValidColor(variant.inside_color_code)"
                                                    class="size-4 rounded-full border border-border"
                                                    :style="{ backgroundColor: variant.inside_color_code }"
                                                />
                                                {{ variant.inside_color_code }}
                                            </span>
                                        </TableCell>
                                        <TableCell class="whitespace-nowrap text-muted-foreground">
                                            <span class="inline-flex items-center gap-2">
                                                <span
                                                    v-if="isValidColor(variant.outside_color_code)"
                                                    class="size-4 rounded-full border border-border"
                                                    :style="{ backgroundColor: variant.outside_color_code }"
                                                />
                                                {{ variant.outside_color_code }}
                                            </span>
                                        </TableCell>
                                        <TableCell class="whitespace-nowrap">
                                            <Badge v-if="variant.is_default" variant="success">Default</Badge>
                                            <span v-else class="text-muted-foreground">—</span>
                                        </TableCell>
                                        <TableCell class="whitespace-nowrap">
                                            <Badge :variant="variant.active ? 'success' : 'muted'">
                                                {{ variant.active ? 'Active' : 'Inactive' }}
                                            </Badge>
                                        </TableCell>
                                        <TableCell class="whitespace-nowrap text-right">
                                            <div class="inline-flex items-center gap-1">
                                                <Button
                                                    type="button"
                                                    variant="outline"
                                                    size="icon-sm"
                                                    :aria-label="`Edit variant ${variant.name}`"
                                                    @click="openEditVariantDialog(variant)"
                                                >
                                                    <Pencil class="size-4" />
                                                </Button>
                                                <Button
                                                    type="button"
                                                    variant="outline"
                                                    size="icon-sm"
                                                    :aria-label="`Remove variant ${variant.name}`"
                                                    @click="removeVariant(variant)"
                                                >
                                                    <Trash2 class="size-4" />
                                                </Button>
                                            </div>
                                        </TableCell>
                                    </TableRow>
                                </TableBody>
                            </Table>
                        </div>
                    </div>

                    <p class="text-sm text-muted-foreground">
                        Variant changes are applied when the article is saved. This list is the complete state: a
                        removed variant is deleted together with its example image.
                    </p>
                </AdminFormSection>

                <AdminFormSection id="section-price" title="Price">
                    <Alert v-if="fieldErrors.price" variant="destructive" data-form-error>
                        {{ fieldErrors.price }}
                    </Alert>

                    <AdminPriceEditor
                        description="Article prices are calculated by the backend; changed inputs stay visible."
                        :form="articlePrice.form"
                        :fields="articlePrice.fields"
                        :price="articlePrice.lastCalculatedPrice.value"
                        :vat-options="vats"
                        :is-calculating="articlePrice.isCalculating.value"
                        :setup-error="articlePrice.setupError.value"
                        :error="articlePrice.error.value"
                        :input-error="articlePrice.inputError.value"
                        :disabled="submission.processing"
                        retry-label="Try again"
                        @retry-calculation="articlePrice.calculateNow"
                        @purchase-vat-change="articlePrice.setPurchaseVatId"
                        @sales-vat-change="articlePrice.setSalesVatId"
                        @purchase-mode-change="articlePrice.setPurchaseCalculationMode"
                        @sales-mode-change="articlePrice.setSalesCalculationMode"
                        @purchase-active-row-change="articlePrice.setPurchaseActiveRow"
                        @sales-active-row-change="articlePrice.setSalesActiveRow"
                        @purchase-price-change="articlePrice.setPurchasePrice"
                        @purchase-cost-change="articlePrice.setPurchaseCost"
                        @purchase-cost-percent-change="articlePrice.setPurchaseCostPercent"
                        @sales-margin-change="articlePrice.setSalesMargin"
                        @sales-margin-percent-change="articlePrice.setSalesMarginPercent"
                        @sales-total-change="articlePrice.setSalesTotal"
                        @discount-type-change="articlePrice.setDiscountType"
                        @discount-value-change="articlePrice.setDiscountValue"
                    />
                </AdminFormSection>

                <div
                    class="sticky bottom-0 z-10 flex items-center gap-2 rounded-lg border border-border bg-background/95 p-3 shadow-sm backdrop-blur sm:gap-3 sm:p-4"
                >
                    <Button type="submit" :disabled="submission.processing || deletion.processing">
                        {{ submission.processing ? 'Saving...' : 'Save' }}
                    </Button>
                    <Button as-child type="button" variant="outline" :disabled="deletion.processing">
                        <Link :href="listUrl">Cancel</Link>
                    </Button>

                    <template v-if="isEditMode">
                        <Button
                            type="button"
                            variant="destructive"
                            class="ml-auto"
                            aria-label="Delete"
                            :disabled="submission.processing || deletion.processing"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            <span class="hidden sm:inline">Delete</span>
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete article?"
                            :description="`This permanently deletes ${general.name || 'this article'} including its mug details and variants. This action cannot be undone.`"
                            confirm-label="Delete"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-mug"
                            @confirm="deleteCurrentArticle"
                        />
                    </template>
                </div>
            </form>

            <AdminFormSectionNav :sections="SECTIONS" class="hidden lg:sticky lg:top-6 lg:block" />
        </div>

        <AdminMugVariantDialog
            v-model:open="isVariantDialogOpen"
            :variant="editingVariant"
            :is-only-variant="variantDialogLocksDefault"
            @save="saveVariant"
        />
    </section>
</template>
