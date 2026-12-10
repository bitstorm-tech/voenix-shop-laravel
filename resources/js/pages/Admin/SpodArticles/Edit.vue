<script setup lang="ts">
import { computed, reactive, shallowRef } from 'vue';
import { Link, useForm, usePage } from '@inertiajs/vue3';
import { ArrowLeft, ChevronDown, Trash2 } from 'lucide-vue-next';
import AdminPriceEditor from '@/components/admin/pricing/AdminPriceEditor.vue';
import AdminEditorSummary, { type EditorSummaryFact } from '@/components/admin/shared/AdminEditorSummary.vue';
import AdminFormSection from '@/components/admin/shared/AdminFormSection.vue';
import AdminFormSectionNav from '@/components/admin/shared/AdminFormSectionNav.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import AdminSpodPrintFrameViewer from '@/components/admin/spod-articles/AdminSpodPrintFrameViewer.vue';
import AdminSpodSizeChart from '@/components/admin/spod-articles/AdminSpodSizeChart.vue';
import AdminSpodVariantGroups from '@/components/admin/spod-articles/AdminSpodVariantGroups.vue';
import { Alert } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useAdminPriceForm } from '@/composables/useAdminPriceForm';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { formatCents } from '@/lib/adminPrice';
import { formatAdminStamp } from '@/lib/adminStamp';
import { revealFirstFormError } from '@/lib/formErrors';
import { spodMockupImageUrl, spodSizeChartImageUrl } from '@/lib/spodImages';
import { cn } from '@/lib/utils';
import type { ArticleCategory, ArticleSubcategory } from '@/types/articleCategory';
import type { CalculatedPrice } from '@/types/price';
import type { EditableSpodArticle } from '@/types/spodArticle';
import type { Vat } from '@/types/vat';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    article: EditableSpodArticle;
    price: CalculatedPrice | null;
    default_price: CalculatedPrice | null;
    categories: ArticleCategory[];
    subcategories: ArticleSubcategory[];
    vats: Vat[];
}>();

/**
 * A SPOD article has two owners, and so has this page: the Spreadconnect, Print and Variants
 * sections show what a sync run wrote, and the other sections edit what the shop decides about it.
 * There is no create mode, no variant editing and no frame editing, because a sync run creates the
 * article, the variants are the partner's, and the sync measures the print frame.
 */
const SECTIONS = [
    { id: 'section-spreadconnect', label: 'Spreadconnect' },
    { id: 'section-general', label: 'General' },
    { id: 'section-price', label: 'Price' },
    { id: 'section-print', label: 'Print' },
    { id: 'section-variants', label: 'Variants' },
];

/** The value a select shows while nothing is picked; a select cannot hold `null`. */
const NONE_VALUE = 'none';

const FIELD_ERROR_KEYS = [
    'active',
    'article_category_id',
    'article_subcategory_id',
    'default_variant_id',
    'price',
] as const;

type FieldErrorKey = (typeof FIELD_ERROR_KEYS)[number];

const page = usePage();
// The list's filters travel along in the query string, so saving or deleting returns to them.
const listQuery = new URL(page.url, window.location.origin).search;
const listUrl = `/admin/spod-articles${listQuery}`;

const articlePrice = useAdminPriceForm({ persistence: 'optional' });
articlePrice.initialize(props.price, props.default_price);

const shop = reactive({
    active: props.article.active,
    article_category_id: props.article.article_category_id,
    article_subcategory_id: props.article.article_subcategory_id,
    // A sync run may have deactivated the stored default, and only active variants are offered, so
    // only an active default is preselected.
    default_variant_id: props.article.spod_variants.find((variant) => variant.is_default && variant.active)?.id ?? null,
});

const fieldErrors = reactive<Partial<Record<FieldErrorKey, string>>>({});
const generalError = shallowRef<string | null>(null);
const showLongDescription = shallowRef(false);
const isDeleteDialogOpen = shallowRef(false);

const submission = useForm({});
const deletion = useForm({});

const isMissingAtSpreadconnect = computed(() => props.article.missing_since !== null);

const filteredSubcategories = computed(() =>
    props.subcategories.filter((subcategory) => subcategory.article_category_id === shop.article_category_id),
);

const categorySelectValue = computed({
    get: () => shop.article_category_id?.toString() ?? NONE_VALUE,
    set: (value: string) => {
        shop.article_category_id = value === NONE_VALUE ? null : Number(value);
        if (
            shop.article_subcategory_id !== null &&
            !filteredSubcategories.value.some((subcategory) => subcategory.id === shop.article_subcategory_id)
        ) {
            shop.article_subcategory_id = null;
        }
    },
});

const subcategorySelectValue = computed({
    get: () => shop.article_subcategory_id?.toString() ?? NONE_VALUE,
    set: (value: string) => {
        shop.article_subcategory_id = value === NONE_VALUE ? null : Number(value);
    },
});

const appearanceById = computed(
    () => new Map(props.article.spod_appearances.map((appearance) => [appearance.id, appearance])),
);

/** Only an active variant may be the one a customer sees first, so only those are offered. */
const activeVariants = computed(() =>
    props.article.spod_variants
        .filter((variant) => variant.active)
        .map((variant) => ({
            id: variant.id,
            name: `${appearanceById.value.get(variant.spod_appearance_id)?.color_name ?? '?'} / ${variant.size_label}`,
            spod_appearance_id: variant.spod_appearance_id,
        })),
);

const defaultVariantSelectValue = computed({
    get: () => shop.default_variant_id?.toString() ?? NONE_VALUE,
    set: (value: string) => {
        shop.default_variant_id = value === NONE_VALUE ? null : Number(value);
    },
});

const pageTitle = computed(() => `Edit SPOD Article (${props.article.name})`);

const summaryFacts = computed<EditorSummaryFact[]>(() => {
    const category = props.categories.find((entry) => entry.id === shop.article_category_id);
    const price = articlePrice.lastCalculatedPrice.value;

    return [
        { label: 'Product type', value: props.article.product_type_name },
        { label: 'Category', value: category?.name ?? null },
        { label: 'Price', value: price ? `${formatCents(price.sales_total.gross)} EUR` : null },
        { label: 'Supplier', value: props.article.supplier.name },
        { label: 'Last synced', value: formatAdminStamp(props.article.synced_at) },
    ];
});

/** The mockup of the default variant's colour: the backdrop the shop editor draws the frame on. */
const mockupUrl = computed(() => {
    const appearanceId = props.article.spod_variants.find(
        (variant) => variant.id === shop.default_variant_id,
    )?.spod_appearance_id;
    const mockup = appearanceId
        ? appearanceById.value.get(appearanceId)?.spod_images.find((image) => image.role === 'MOCKUP')
        : undefined;

    return mockup ? spodMockupImageUrl(mockup.filename, 1000) : null;
});

const sizeChartUrl = computed(() =>
    props.article.size_chart_image_filename
        ? spodSizeChartImageUrl(props.article.size_chart_image_filename, 400)
        : null,
);

function clearErrors() {
    for (const key of FIELD_ERROR_KEYS) {
        fieldErrors[key] = undefined;
    }
    generalError.value = null;
}

function applySaveErrors(errors: Record<string, string>) {
    clearErrors();
    const other: string[] = [];

    for (const [path, message] of Object.entries(errors)) {
        const field = path.startsWith('price.') ? 'price' : path;
        if ((FIELD_ERROR_KEYS as readonly string[]).includes(field)) {
            fieldErrors[field as FieldErrorKey] ??= message;
        } else {
            other.push(message);
        }
    }

    generalError.value = other.length > 0 ? other.join(' ') : null;
}

/** The database refuses an active article without a category; the rest of the rules are the server's. */
function validate(): boolean {
    clearErrors();

    if (shop.active) {
        if (shop.article_category_id === null) {
            fieldErrors.article_category_id = 'An active article requires a category.';
        }
        if (shop.default_variant_id === null) {
            fieldErrors.default_variant_id = 'An active article requires an active default variant.';
        }
        if (isMissingAtSpreadconnect.value) {
            fieldErrors.active = 'An article that is missing at Spreadconnect cannot be activated.';
        }
    }

    return FIELD_ERROR_KEYS.every((key) => fieldErrors[key] === undefined);
}

async function saveArticle() {
    if (submission.processing) {
        return;
    }

    const isFormValid = validate();

    if (articlePrice.isCalculationPending.value && articlePrice.error.value === null) {
        await articlePrice.calculateNow();
    }

    const isPriceValid = articlePrice.validateForSave();

    if (!isFormValid || !isPriceValid) {
        await revealFirstFormError();
        return;
    }

    // An omitted price keeps the one the article has.
    const price = articlePrice.getSavePayload();

    if (shop.active && price === undefined && !articlePrice.hasExistingPrice.value) {
        fieldErrors.price = 'An active article requires a price.';
        await revealFirstFormError();
        return;
    }

    submission
        .transform(() => ({ ...shop, price }))
        .put(`/admin/spod-articles/${props.article.id}${listQuery}`, {
            preserveScroll: true,
            onError: async (errors) => {
                applySaveErrors(errors);
                await revealFirstFormError();
            },
        });
}

function deleteCurrentArticle() {
    deletion.delete(`/admin/spod-articles/${props.article.id}${listQuery}`, {
        onError: () => (isDeleteDialogOpen.value = false),
    });
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader :title="pageTitle">
            <template #summary>
                <AdminEditorSummary :facts="summaryFacts">
                    <div class="flex items-center gap-2">
                        <Checkbox id="article-active" v-model="shop.active" />
                        <Label for="article-active" class="font-medium">Active</Label>
                        <Badge :variant="shop.active ? 'success' : 'muted'" data-testid="active-badge">
                            {{ shop.active ? 'Visible in shop' : 'Not in shop' }}
                        </Badge>
                    </div>
                    <Badge v-if="isMissingAtSpreadconnect" variant="warning" data-testid="spod-missing-badge">
                        Missing at Spreadconnect
                    </Badge>
                </AdminEditorSummary>
                <p v-if="fieldErrors.active" class="text-sm text-destructive" data-form-error>
                    {{ fieldErrors.active }}
                </p>
                <p v-else class="text-xs text-muted-foreground">
                    An active article needs a category, a price, an active default variant, and a measured print frame.
                </p>
            </template>
            <template #actions>
                <Button as-child variant="outline" size="sm" class="self-start">
                    <Link :href="listUrl">
                        <ArrowLeft class="size-4" />
                        All SPOD Articles
                    </Link>
                </Button>
            </template>
        </AdminPageHeader>

        <div class="lg:grid lg:grid-cols-[minmax(0,1fr)_10rem] lg:items-start lg:gap-8">
            <form class="min-w-0 max-w-5xl space-y-4" @submit.prevent="saveArticle">
                <Alert v-if="generalError" variant="destructive" data-form-error>
                    {{ generalError }}
                </Alert>

                <Alert v-if="isMissingAtSpreadconnect" variant="destructive" data-testid="missing-alert">
                    Spreadconnect no longer lists this article. It was deactivated and cannot be activated again until a
                    sync run finds it.
                </Alert>

                <AdminFormSection
                    id="section-spreadconnect"
                    title="Spreadconnect"
                    description="What this article is, as the last sync run found it. Everything here belongs to the Spreadconnect backoffice and is overwritten by the next run. Change it over there, not here."
                    read-only
                >
                    <div class="space-y-4" data-testid="spod-identity">
                        <dl class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                            <div>
                                <dt class="text-xs text-muted-foreground">Name</dt>
                                <dd class="font-medium text-foreground">{{ article.name }}</dd>
                            </div>
                            <div>
                                <dt class="text-xs text-muted-foreground">Article ID</dt>
                                <dd class="text-foreground">{{ article.spreadconnect_article_id }}</dd>
                            </div>
                            <div>
                                <dt class="text-xs text-muted-foreground">Environment</dt>
                                <dd class="text-foreground">{{ article.environment }}</dd>
                            </div>
                            <div>
                                <dt class="text-xs text-muted-foreground">Last synced</dt>
                                <dd class="text-foreground" data-testid="spod-synced-at">
                                    {{ formatAdminStamp(article.synced_at) }}
                                </dd>
                            </div>
                            <div v-if="article.missing_since" class="sm:col-span-2 lg:col-span-4">
                                <dt class="text-xs text-muted-foreground">Missing since</dt>
                                <dd class="text-foreground">{{ formatAdminStamp(article.missing_since) }}</dd>
                            </div>
                        </dl>

                        <div>
                            <p class="text-xs text-muted-foreground">Short description</p>
                            <p class="text-foreground">{{ article.description_short }}</p>
                        </div>

                        <Collapsible v-model:open="showLongDescription">
                            <CollapsibleTrigger as-child>
                                <Button type="button" variant="outline" size="sm" data-testid="long-description">
                                    <ChevronDown
                                        :class="cn('size-4 transition-transform', showLongDescription && 'rotate-180')"
                                    />
                                    {{ showLongDescription ? 'Hide' : 'Show' }} long description
                                </Button>
                            </CollapsibleTrigger>
                            <CollapsibleContent class="pt-3">
                                <p class="whitespace-pre-line text-foreground">{{ article.description_long }}</p>
                            </CollapsibleContent>
                        </Collapsible>
                    </div>
                </AdminFormSection>

                <AdminFormSection
                    id="section-general"
                    title="General"
                    description="How the shop sorts this article and which variant a customer sees first."
                >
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
                            :hint="shop.article_category_id === null ? 'Select a category first.' : undefined"
                        >
                            <Select v-model="subcategorySelectValue" :disabled="shop.article_category_id === null">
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

                    <FormField
                        label="Default variant"
                        for="article-default-variant"
                        :error="fieldErrors.default_variant_id"
                        hint="The colour and size a customer sees first. Only active variants can be picked. The mockup of its colour is the picture the print frame is drawn on."
                    >
                        <Select v-model="defaultVariantSelectValue">
                            <SelectTrigger id="article-default-variant" data-testid="default-variant-select">
                                <SelectValue placeholder="Select default variant" />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem :value="NONE_VALUE">No default variant</SelectItem>
                                <SelectItem
                                    v-for="variant in activeVariants"
                                    :key="variant.id"
                                    :value="variant.id.toString()"
                                >
                                    {{ variant.name }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                    </FormField>
                </AdminFormSection>

                <AdminFormSection id="section-price" title="Price">
                    <Alert v-if="fieldErrors.price" variant="destructive" data-form-error>
                        {{ fieldErrors.price }}
                    </Alert>

                    <AdminPriceEditor
                        description="A sync run keeps the purchase price in step with Spreadconnect; the sales price is yours."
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

                <AdminFormSection
                    id="section-print"
                    title="Print"
                    description="Where the customer's design sits on the product, as the last sync measured it from the Spreadconnect hotspot. Drawn on the mockup of the default variant's colour."
                    read-only
                >
                    <AdminSpodPrintFrameViewer
                        :frame="article.print_frame"
                        :mask="article.print_mask"
                        :hotspot="article.hotspot"
                        :mockup-url="mockupUrl"
                    />
                </AdminFormSection>

                <AdminFormSection
                    id="section-variants"
                    title="Variants"
                    description="The colours and sizes of this article as the last sync run found them. Spreadconnect decides which exist and which are offered."
                    read-only
                >
                    <AdminSpodVariantGroups
                        v-if="article.spod_variants.length > 0"
                        :variants="article.spod_variants"
                        :appearances="article.spod_appearances"
                    />
                    <p v-else class="text-sm text-muted-foreground">
                        This article has no variant. The last sync run found none.
                    </p>

                    <div class="space-y-3 border-t border-border pt-5">
                        <h3 class="text-base font-semibold text-foreground">Size chart</h3>
                        <img
                            v-if="sizeChartUrl"
                            :src="sizeChartUrl"
                            alt="Size chart"
                            class="size-24 rounded-lg border border-border bg-muted/20 object-contain"
                            data-testid="size-chart-preview"
                        />
                        <p v-else class="text-sm text-muted-foreground">
                            Spreadconnect published no size chart for this product type.
                        </p>
                        <AdminSpodSizeChart
                            v-if="article.size_measurements.length > 0"
                            :measurements="article.size_measurements"
                        />
                        <p v-else class="text-sm text-muted-foreground">
                            Spreadconnect published no measurements for these sizes.
                        </p>
                    </div>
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
                        :description="`This permanently deletes ${article.name} including its synced variants and their images. A later sync run creates it again.`"
                        confirm-label="Delete"
                        :deleting="deletion.processing"
                        confirm-test-id="confirm-delete-article"
                        @confirm="deleteCurrentArticle"
                    />
                </div>
            </form>

            <AdminFormSectionNav :sections="SECTIONS" class="hidden lg:sticky lg:top-6 lg:block" />
        </div>
    </section>
</template>
