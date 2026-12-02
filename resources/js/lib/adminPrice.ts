import type {
    CalculatedPrice,
    PriceAmount,
    PriceCalculationMode,
    PriceDiscountType,
    PriceInput,
    PurchaseActiveRow,
    SalesActiveRow,
} from '@/types/price';

export interface AdminPriceFormState {
    purchaseVatId: number | null;
    purchaseCalculationMode: PriceCalculationMode;
    purchaseActiveRow: PurchaseActiveRow;
    purchasePriceInputCents: number;
    purchaseCostInputCents: number;
    purchaseCostPercent: number;
    salesVatId: number | null;
    salesCalculationMode: PriceCalculationMode;
    salesActiveRow: SalesActiveRow;
    salesMarginInputCents: number;
    salesMarginPercent: number;
    salesTotalInputCents: number;
    discountType: PriceDiscountType | null;
    /** The percentage, or the whole cents of a fixed amount; `null` while no discount is set. */
    discountValue: number | null;
}

export interface AdminPriceFieldTexts {
    purchasePrice: string;
    purchaseCost: string;
    purchaseCostPercent: string;
    salesMargin: string;
    salesMarginPercent: string;
    salesTotal: string;
    discountValue: string;
}

const moneyFormatter = new Intl.NumberFormat('de-DE', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
});

const percentFormatter = new Intl.NumberFormat('de-DE', {
    minimumFractionDigits: 0,
    maximumFractionDigits: 2,
});

export function parseGermanDecimal(value: string): number | null {
    const compactValue = value.trim().replace(/\s/g, '');

    if (compactValue === '') {
        return 0;
    }

    const lastComma = compactValue.lastIndexOf(',');
    const lastDot = compactValue.lastIndexOf('.');
    const decimalSeparator = lastComma > lastDot ? ',' : lastDot > -1 ? '.' : null;
    const normalized =
        decimalSeparator === ','
            ? compactValue.replace(/\./g, '').replace(',', '.')
            : decimalSeparator === '.'
              ? compactValue.replace(/,/g, '')
              : compactValue;

    if (!/^-?\d+(\.\d+)?$/.test(normalized)) {
        return null;
    }

    const parsedValue = Number(normalized);
    return Number.isFinite(parsedValue) ? parsedValue : null;
}

export function parseGermanMoneyToCents(value: string): number | null {
    const parsedValue = parseGermanDecimal(value);
    return parsedValue === null ? null : Math.round(parsedValue * 100);
}

export function parseGermanPercent(value: string): number | null {
    return parseGermanDecimal(value);
}

/**
 * The server accepts an active percentage with at most two decimal places and four integer
 * digits: `0` through `9999.99` for the purchase cost and `-9999.99` through `9999.99` for the
 * sales margin, where a negative margin can be valid.
 */
export const MAX_PERCENT_VALUE = 9999.99;
export const PERCENT_DECIMAL_PLACES = 2;

/** A percentage discount may take the whole price but not more. */
export const MAX_DISCOUNT_PERCENT = 100;

export type PercentValidationError = 'scale' | 'range';

export function validatePercentValue(
    value: number,
    { allowNegative, maximum = MAX_PERCENT_VALUE }: { allowNegative: boolean; maximum?: number },
): PercentValidationError | null {
    if (countDecimalPlaces(value) > PERCENT_DECIMAL_PLACES) {
        return 'scale';
    }

    const minimum = allowNegative ? -maximum : 0;
    return value < minimum || value > maximum ? 'range' : null;
}

/** Trailing zeros do not add precision, so `12,340` counts as two decimal places. */
function countDecimalPlaces(value: number) {
    const text = String(value);
    if (text.includes('e') || text.includes('E')) {
        return Number.POSITIVE_INFINITY;
    }

    return text.split('.')[1]?.length ?? 0;
}

export function formatCents(value: number) {
    return moneyFormatter.format(value / 100);
}

/** Takes the server's decimal strings as well as numbers. */
export function formatPercent(value: number | string) {
    return percentFormatter.format(Number(value));
}

export function getModeAmount(amount: PriceAmount, mode: PriceCalculationMode) {
    return mode === 'NET' ? amount.net : amount.gross;
}

/** The three columns every amount row of the price editor is written in. */
export type AmountColumn = 'net' | 'tax' | 'gross';

export function amountValue(amount: PriceAmount | undefined, column: AmountColumn) {
    return amount ? formatCents(amount[column]) : '0,00';
}

/** The column the calculation mode is typed in: Netto edits the net column, Brutto the gross one. */
export function isModeColumn(column: AmountColumn, mode: PriceCalculationMode) {
    return (column === 'net' && mode === 'NET') || (column === 'gross' && mode === 'GROSS');
}

export function createPriceFormFromPrice(price: CalculatedPrice): AdminPriceFormState {
    return {
        purchaseVatId: price.purchase_vat_id,
        purchaseCalculationMode: price.purchase_calculation_mode,
        purchaseActiveRow: price.purchase_active_row,
        purchasePriceInputCents: price.purchase_price_input_cents,
        purchaseCostInputCents: price.purchase_cost_input_cents,
        purchaseCostPercent: Number(price.purchase_cost_percent),
        salesVatId: price.sales_vat_id,
        salesCalculationMode: price.sales_calculation_mode,
        salesActiveRow: price.sales_active_row,
        salesMarginInputCents: price.sales_margin_input_cents,
        salesMarginPercent: Number(price.sales_margin_percent),
        salesTotalInputCents: price.sales_total_input_cents,
        discountType: price.discount_type,
        discountValue: price.discount_value === null ? null : Number(price.discount_value),
    };
}

export function createEmptyPriceForm(): AdminPriceFormState {
    return {
        purchaseVatId: null,
        purchaseCalculationMode: 'NET',
        purchaseActiveRow: 'COST',
        purchasePriceInputCents: 0,
        purchaseCostInputCents: 0,
        purchaseCostPercent: 0,
        salesVatId: null,
        salesCalculationMode: 'GROSS',
        salesActiveRow: 'TOTAL',
        salesMarginInputCents: 0,
        salesMarginPercent: 0,
        salesTotalInputCents: 0,
        discountType: null,
        discountValue: null,
    };
}

export function createFieldTextsFromForm(form: AdminPriceFormState): AdminPriceFieldTexts {
    return {
        purchasePrice: formatCents(form.purchasePriceInputCents),
        purchaseCost: formatCents(form.purchaseCostInputCents),
        purchaseCostPercent: formatPercent(form.purchaseCostPercent),
        salesMargin: formatCents(form.salesMarginInputCents),
        salesMarginPercent: formatPercent(form.salesMarginPercent),
        salesTotal: formatCents(form.salesTotalInputCents),
        discountValue: formatDiscountValue(form),
    };
}

/** A fixed amount is typed and shown in euro, a percentage as a plain percentage. */
function formatDiscountValue(form: AdminPriceFormState) {
    if (form.discountType === null || form.discountValue === null) {
        return '';
    }

    return form.discountType === 'FIXED_AMOUNT' ? formatCents(form.discountValue) : formatPercent(form.discountValue);
}

/**
 * Only the active row's inputs are sent; the inactive ones go as zero, which the server stores
 * for them anyway, so a rejected value left in an inactive row cannot block the calculation.
 */
export function buildPriceInputFromForm(form: AdminPriceFormState): PriceInput | null {
    if (form.purchaseVatId === null || form.salesVatId === null) {
        return null;
    }

    return {
        purchase_vat_id: form.purchaseVatId,
        purchase_calculation_mode: form.purchaseCalculationMode,
        purchase_active_row: form.purchaseActiveRow,
        purchase_price_input_cents: form.purchasePriceInputCents,
        purchase_cost_input_cents: form.purchaseActiveRow === 'COST' ? form.purchaseCostInputCents : 0,
        purchase_cost_percent: form.purchaseActiveRow === 'COST_PERCENT' ? form.purchaseCostPercent : 0,
        sales_vat_id: form.salesVatId,
        sales_calculation_mode: form.salesCalculationMode,
        sales_active_row: form.salesActiveRow,
        sales_margin_input_cents: form.salesActiveRow === 'MARGIN' ? form.salesMarginInputCents : 0,
        sales_margin_percent: form.salesActiveRow === 'MARGIN_PERCENT' ? form.salesMarginPercent : 0,
        sales_total_input_cents: form.salesActiveRow === 'TOTAL' ? form.salesTotalInputCents : 0,
        discount_type: form.discountType,
        discount_value: form.discountValue,
    };
}
