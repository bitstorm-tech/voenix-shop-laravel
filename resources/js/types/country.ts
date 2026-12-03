export interface Country {
    id: number;
    name: string;
    code: string;
    shipping_cost_cents: number;
    free_shipping_threshold_cents: number | null;
}

/** A country the shop ships to, as the storefront sees it. */
export interface ShippingCountry {
    name: string;
    code: string;
    dial_code: string | null;
    shipping_cost_cents: number;
    free_shipping_threshold_cents: number | null;
}
