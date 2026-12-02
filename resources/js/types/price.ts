export type PriceCalculationMode = 'NET' | 'GROSS';
export type PurchaseActiveRow = 'COST' | 'COST_PERCENT';
export type SalesActiveRow = 'MARGIN' | 'MARGIN_PERCENT' | 'TOTAL';
export type PriceDiscountType = 'PERCENTAGE' | 'FIXED_AMOUNT';

export interface PriceAmount {
    net: number;
    tax: number;
    gross: number;
}

/** Percentages are sent as numbers; the server answers them as exact decimal strings. */
export interface PriceInput {
    purchase_vat_id: number;
    purchase_calculation_mode: PriceCalculationMode;
    purchase_active_row: PurchaseActiveRow;
    purchase_price_input_cents: number;
    purchase_cost_input_cents: number;
    purchase_cost_percent: number;
    sales_vat_id: number;
    sales_calculation_mode: PriceCalculationMode;
    sales_active_row: SalesActiveRow;
    sales_margin_input_cents: number;
    sales_margin_percent: number;
    sales_total_input_cents: number;
    discount_type: PriceDiscountType | null;
    /** The percentage, or the whole cents of a fixed amount. */
    discount_value: number | null;
}

type Decimal = string;

/**
 * A calculated price. On the sales side an unqualified name is the effective value the customer
 * pays, a `regular_` one the value before the discount.
 */
export interface CalculatedPrice extends Omit<
    PriceInput,
    'purchase_cost_percent' | 'sales_margin_percent' | 'discount_value'
> {
    purchase_cost_percent: Decimal;
    sales_margin_percent: Decimal;
    discount_value: Decimal | null;
    purchase_price: PriceAmount;
    purchase_cost: PriceAmount;
    calculated_purchase_cost_percent: Decimal;
    purchase_total: PriceAmount;
    regular_sales_margin: PriceAmount;
    calculated_regular_sales_margin_percent: Decimal;
    regular_sales_total: PriceAmount;
    sales_discount: PriceAmount;
    sales_margin: PriceAmount;
    calculated_sales_margin_percent: Decimal;
    sales_total: PriceAmount;
}
