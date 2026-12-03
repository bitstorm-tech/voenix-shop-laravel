import type { Country } from '@/types/country';

export interface Supplier {
    id: number;
    name: string;
    title: string | null;
    first_name: string | null;
    last_name: string | null;
    street: string | null;
    house_number: string | null;
    city: string | null;
    postal_code: string | null;
    country_id: number | null;
    phone_number1: string | null;
    phone_number2: string | null;
    phone_number3: string | null;
    email: string | null;
    website: string | null;
    country: Country | null;
    logins: SupplierLogin[];
}

/** A user who signs in to the supplier portal for the supplier. */
export interface SupplierLogin {
    id: number;
    email: string;
    created_at: string;
}
