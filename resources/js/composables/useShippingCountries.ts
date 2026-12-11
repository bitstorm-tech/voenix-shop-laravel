import { computed, shallowRef, watch } from 'vue';
import type { ShippingCountry } from '@/types/country';

export function useShippingCountries(initial: () => ShippingCountry[] | null) {
    const list = shallowRef(initial());
    const loading = shallowRef(false);
    watch(initial, (countries) => (list.value = countries));

    async function retry() {
        if (loading.value) return;
        loading.value = true;
        try {
            const response = await fetch('/api/countries', {
                cache: 'no-store',
                headers: { Accept: 'application/json' },
            });
            const data = response.ok ? await response.json() : null;
            list.value = Array.isArray(data) ? data : null;
        } catch {
            list.value = null;
        } finally {
            loading.value = false;
        }
    }

    return {
        countries: computed(() => list.value ?? []),
        failed: computed(() => list.value === null),
        loading,
        retry,
    };
}
