/** A postal address as a form edits it: a field the server stores as `null` is blank here. */
export interface Address {
    first_name: string;
    last_name: string;
    street: string;
    house_number: string;
    postal_code: string;
    city: string;
    country: string;
    phone: string;
}

export function createEmptyAddress(): Address {
    return {
        first_name: '',
        last_name: '',
        street: '',
        house_number: '',
        postal_code: '',
        city: '',
        country: '',
        phone: '',
    };
}

export function addressFrom(stored: Partial<Record<keyof Address, string | null>> | null): Address {
    const address = createEmptyAddress();
    for (const field of Object.keys(address) as (keyof Address)[]) {
        address[field] = stored?.[field] ?? '';
    }
    return address;
}
