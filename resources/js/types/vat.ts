export interface Vat {
    id: number;
    name: string;
    percent: number;
    description: string | null;
    is_default: boolean;
}
