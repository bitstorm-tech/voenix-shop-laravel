export interface Country {
    id: number;
    name: string;
    code: string;
    shipping_cost_cents: number;
    free_shipping_threshold_cents: number | null;
}
