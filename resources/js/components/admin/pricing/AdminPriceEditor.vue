<script setup lang="ts">
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import PriceDiscountCard from './PriceDiscountCard.vue';
import PriceSectionCard from './PriceSectionCard.vue';
import type { AdminPriceFieldTexts, AdminPriceFormState } from '@/lib/adminPrice';
import type {
    CalculatedPrice,
    PriceCalculationMode,
    PriceDiscountType,
    PurchaseActiveRow,
    SalesActiveRow,
} from '@/types/price';
import type { Vat } from '@/types/vat';

const props = withDefaults(
    defineProps<{
        description: string;
        form: Readonly<AdminPriceFormState>;
        fields: Readonly<AdminPriceFieldTexts>;
        price: CalculatedPrice | null;
        vatOptions: Vat[];
        isCalculating: boolean;
        setupError: string | null;
        error: string | null;
        inputError: string | null;
        disabled?: boolean;
        retryLabel?: string;
    }>(),
    {
        disabled: false,
        retryLabel: 'Erneut versuchen',
    },
);

const emit = defineEmits<{
    purchaseVatChange: [vatId: number | null];
    salesVatChange: [vatId: number | null];
    purchaseModeChange: [mode: PriceCalculationMode];
    salesModeChange: [mode: PriceCalculationMode];
    purchaseActiveRowChange: [row: PurchaseActiveRow];
    salesActiveRowChange: [row: SalesActiveRow];
    purchasePriceChange: [value: string];
    purchaseCostChange: [value: string];
    purchaseCostPercentChange: [value: string];
    salesMarginChange: [value: string];
    salesMarginPercentChange: [value: string];
    salesTotalChange: [value: string];
    discountTypeChange: [type: PriceDiscountType | null];
    discountValueChange: [value: string];
    retryCalculation: [];
}>();
</script>

<template>
    <div class="space-y-4">
        <Alert v-if="props.setupError" variant="destructive" data-form-error>
            {{ props.setupError }}
        </Alert>

        <template v-else>
            <div class="flex min-h-6 items-center justify-between gap-3">
                <p class="text-sm text-muted-foreground">
                    {{ props.description }}
                </p>
                <span
                    v-if="props.isCalculating"
                    class="inline-flex shrink-0 items-center rounded-full bg-primary/10 px-2.5 py-1 text-xs font-medium text-primary"
                >
                    Berechnet...
                </span>
            </div>

            <div v-if="props.inputError || props.error" class="space-y-3">
                <Alert variant="destructive" data-form-error>
                    {{ props.inputError || props.error }}
                </Alert>
                <Button
                    v-if="props.error && !props.inputError"
                    type="button"
                    variant="outline"
                    :disabled="props.disabled || props.isCalculating"
                    @click="emit('retryCalculation')"
                >
                    {{ props.retryLabel }}
                </Button>
            </div>

            <fieldset :disabled="props.disabled" class="min-w-0 divide-y divide-border">
                <PriceSectionCard
                    class="py-5 first:pt-0"
                    kind="purchase"
                    title="Einkauf"
                    subtitle="Einkaufspreise und Berechnungen"
                    :form="props.form"
                    :fields="props.fields"
                    :price="props.price"
                    :vat-options="props.vatOptions"
                    @purchase-vat-change="emit('purchaseVatChange', $event)"
                    @sales-vat-change="emit('salesVatChange', $event)"
                    @purchase-mode-change="emit('purchaseModeChange', $event)"
                    @sales-mode-change="emit('salesModeChange', $event)"
                    @purchase-active-row-change="emit('purchaseActiveRowChange', $event)"
                    @sales-active-row-change="emit('salesActiveRowChange', $event)"
                    @purchase-price-change="emit('purchasePriceChange', $event)"
                    @purchase-cost-change="emit('purchaseCostChange', $event)"
                    @purchase-cost-percent-change="emit('purchaseCostPercentChange', $event)"
                    @sales-margin-change="emit('salesMarginChange', $event)"
                    @sales-margin-percent-change="emit('salesMarginPercentChange', $event)"
                    @sales-total-change="emit('salesTotalChange', $event)"
                />

                <PriceSectionCard
                    class="py-5"
                    kind="sales"
                    title="Verkauf"
                    subtitle="Verkaufspreise und Margenberechnungen"
                    :form="props.form"
                    :fields="props.fields"
                    :price="props.price"
                    :vat-options="props.vatOptions"
                    @purchase-vat-change="emit('purchaseVatChange', $event)"
                    @sales-vat-change="emit('salesVatChange', $event)"
                    @purchase-mode-change="emit('purchaseModeChange', $event)"
                    @sales-mode-change="emit('salesModeChange', $event)"
                    @purchase-active-row-change="emit('purchaseActiveRowChange', $event)"
                    @sales-active-row-change="emit('salesActiveRowChange', $event)"
                    @purchase-price-change="emit('purchasePriceChange', $event)"
                    @purchase-cost-change="emit('purchaseCostChange', $event)"
                    @purchase-cost-percent-change="emit('purchaseCostPercentChange', $event)"
                    @sales-margin-change="emit('salesMarginChange', $event)"
                    @sales-margin-percent-change="emit('salesMarginPercentChange', $event)"
                    @sales-total-change="emit('salesTotalChange', $event)"
                />

                <PriceDiscountCard
                    class="pt-5"
                    :form="props.form"
                    :fields="props.fields"
                    :price="props.price"
                    @discount-type-change="emit('discountTypeChange', $event)"
                    @discount-value-change="emit('discountValueChange', $event)"
                />
            </fieldset>
        </template>
    </div>
</template>
