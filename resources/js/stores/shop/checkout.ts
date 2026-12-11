import { router, useForm } from '@inertiajs/vue3';
import { watch } from 'vue';
import type { Address } from '@/types/address';
import type { SharedProps } from '@/types/shop';

interface CheckoutFields {
    shipping_address: Address;
    email: string;
    same_as_shipping: boolean;
    billing_address: Address;
    remember_shipping_address: boolean;
    remember_billing_address: boolean;
}

// Keep one draft in this tab's memory. Neither browser storage nor history should retain edited addresses.
let draft: { cartId: number; owner: string | null; fields: CheckoutFields } | null = null;

router.on('beforeUpdate', ({ detail: { page } }) => {
    const { auth, cart_items_count } = page.props as Partial<SharedProps>;
    if (
        draft &&
        ((auth?.user?.email ?? null) !== draft.owner ||
            cart_items_count === 0 ||
            page.component === 'Shop/OrderConfirmation')
    ) {
        draft = null;
    }
});

router.on('location', () => {
    draft = null;
});

export function useCheckoutForm(cartId: number | null, owner: string | null, defaults: CheckoutFields) {
    const fields = draft && draft.cartId === cartId && draft.owner === owner ? draft.fields : defaults;
    const form = useForm({ ...fields });
    watch(
        () => form.data(),
        (fields) => {
            if (cartId !== null) draft = { cartId, owner, fields };
        },
        { deep: true },
    );
    return form;
}
