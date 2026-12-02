<script setup lang="ts">
import { computed } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { ArrowLeft, Copy } from 'lucide-vue-next';
import AdminPriceEditor from '@/components/admin/pricing/AdminPriceEditor.vue';
import AdminPromptForm from '@/components/admin/prompts/AdminPromptForm.vue';
import AdminFormSection from '@/components/admin/shared/AdminFormSection.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { useAdminPromptEdit } from '@/composables/useAdminPromptEdit';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { CalculatedPrice } from '@/types/price';
import type { EditablePrompt } from '@/types/prompt';
import type { PromptCategory, PromptSubcategory } from '@/types/promptCategory';
import type { PromptSlot, PromptSlotVariant } from '@/types/promptSlot';
import type { Vat } from '@/types/vat';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    prompt: EditablePrompt | null;
    price: CalculatedPrice | null;
    default_price: CalculatedPrice | null;
    categories: PromptCategory[];
    subcategories: PromptSubcategory[];
    slots: PromptSlot[];
    variants: PromptSlotVariant[];
    vats: Vat[];
}>();

// The list's filters travel along in the query string, so the way back keeps them.
const page = usePage();
const editor = useAdminPromptEdit(props, new URL(page.url, window.location.origin).search);

const pageTitle = computed(() => {
    const title = editor.form.title.trim();
    if (editor.isCreate) {
        return title === '' ? 'New Prompt' : `New Prompt (${title})`;
    }

    return title === '' ? 'Edit Prompt' : `Edit Prompt (${title})`;
});

const saveLabel = computed(() => {
    if (editor.form.processing) {
        return editor.isCreate ? 'Creating...' : 'Saving...';
    }

    return editor.isCreate ? 'Create' : 'Save';
});
</script>

<template>
    <section class="max-w-7xl space-y-4">
        <AdminPageHeader :title="pageTitle">
            <template #actions>
                <Button as-child variant="outline">
                    <Link :href="editor.listUrl">
                        <ArrowLeft class="size-4" />
                        All Prompts
                    </Link>
                </Button>
            </template>
        </AdminPageHeader>

        <form class="min-w-0 space-y-4" @submit.prevent="editor.save">
            <Alert v-if="editor.saveError.value" variant="destructive" data-form-error>
                {{ editor.saveError.value }}
            </Alert>

            <AdminFormSection
                title="Prompt"
                description="What the customer picks in the storefront, and the text the image is generated from."
                class="min-w-0"
            >
                <AdminPromptForm
                    :form="editor.form"
                    :field-errors="editor.fieldErrors.value"
                    :categories="categories"
                    :subcategories="subcategories"
                    :slots="slots"
                    :variants="variants"
                    :disabled="editor.form.processing"
                    :upload-example-image="editor.uploadExampleImage"
                    @title-change="editor.setTitle"
                    @prompt-text-change="editor.setPromptText"
                    @llm-change="editor.setLlm"
                    @example-image-selection="editor.markExampleImageSelectionDirty"
                    @example-image-filename-change="editor.setExampleImageFilename"
                    @category-id-change="editor.setCategoryId"
                    @subcategory-id-change="editor.setSubcategoryId"
                    @active-change="editor.setActive"
                    @archived-change="editor.setArchived"
                    @slot-variant-ids-change="editor.setSlotVariantIds"
                    @uploading-change="editor.setUploadingImage"
                />
            </AdminFormSection>

            <AdminFormSection title="Price">
                <AdminPriceEditor
                    :description="
                        editor.isCreate
                            ? 'Configure the complete purchase and sales calculation for this Prompt.'
                            : 'Edit the complete purchase and sales calculation for this Prompt.'
                    "
                    :form="editor.price.form"
                    :fields="editor.price.fields"
                    :price="editor.price.lastCalculatedPrice.value"
                    :vat-options="vats"
                    :is-calculating="editor.price.isCalculating.value"
                    :setup-error="editor.price.setupError.value"
                    :error="editor.price.error.value"
                    :input-error="editor.price.inputError.value"
                    :disabled="editor.form.processing"
                    retry-label="Try again"
                    @retry-calculation="editor.price.calculateNow"
                    @purchase-vat-change="editor.price.setPurchaseVatId"
                    @sales-vat-change="editor.price.setSalesVatId"
                    @purchase-mode-change="editor.price.setPurchaseCalculationMode"
                    @sales-mode-change="editor.price.setSalesCalculationMode"
                    @purchase-active-row-change="editor.price.setPurchaseActiveRow"
                    @sales-active-row-change="editor.price.setSalesActiveRow"
                    @purchase-price-change="editor.price.setPurchasePrice"
                    @purchase-cost-change="editor.price.setPurchaseCost"
                    @purchase-cost-percent-change="editor.price.setPurchaseCostPercent"
                    @sales-margin-change="editor.price.setSalesMargin"
                    @sales-margin-percent-change="editor.price.setSalesMarginPercent"
                    @sales-total-change="editor.price.setSalesTotal"
                    @discount-type-change="editor.price.setDiscountType"
                    @discount-value-change="editor.price.setDiscountValue"
                />
            </AdminFormSection>

            <div
                class="sticky bottom-0 z-10 flex items-center gap-2 rounded-lg border border-border bg-background/95 p-3 shadow-sm backdrop-blur sm:gap-3 sm:p-4"
            >
                <Button type="submit" :disabled="editor.isSaveBlocked.value">
                    {{ saveLabel }}
                </Button>
                <Button type="button" variant="outline" :disabled="editor.form.processing" @click="editor.cancel">
                    Cancel
                </Button>
                <Button
                    type="button"
                    variant="outline"
                    class="ml-auto"
                    aria-label="Copy prompt"
                    :disabled="!editor.canCopyFullPrompt.value"
                    data-testid="prompt-editor-copy-full-prompt"
                    @click="editor.copyFullPrompt"
                >
                    <Copy class="size-4" />
                    <span class="hidden sm:inline">Copy prompt</span>
                </Button>
            </div>
        </form>
    </section>
</template>
