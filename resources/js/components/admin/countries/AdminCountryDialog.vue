<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { useDialogForm } from '@/composables/useDialogForm';
import { formatCents, parseGermanDecimal } from '@/lib/adminPrice';
import type { Country } from '@/types/country';

const props = defineProps<{
    country: Country | null;
}>();

const open = defineModel<boolean>('open', { required: true });

// The two amounts hold the EUR text as typed; `save` sends them as cents.
const form = useForm({
    name: '',
    code: '',
    shipping_cost_cents: '',
    free_shipping_threshold_cents: '',
});
const deletion = useForm({});

const title = computed(() => (props.country ? 'Edit Country' : 'New Country'));
const url = computed(() => (props.country ? `/admin/countries/${props.country.id}` : '/admin/countries'));
const busy = computed(() => form.processing || deletion.processing);

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.country?.id],
    resetForm() {
        const threshold = props.country?.free_shipping_threshold_cents;

        form.defaults({
            name: props.country?.name ?? '',
            code: props.country?.code ?? '',
            shipping_cost_cents: props.country ? formatCents(props.country.shipping_cost_cents) : '',
            free_shipping_threshold_cents: threshold != null ? formatCents(threshold) : '',
        });
        form.reset();
        form.clearErrors();
    },
});

function update(
    field: 'name' | 'code' | 'shipping_cost_cents' | 'free_shipping_threshold_cents',
    value: string | number,
) {
    form[field] = String(value);
    form.clearErrors(field);
}

// Blank stays blank for the server to judge; text that is no EUR amount of whole cents is NaN.
function eurToCents(text: string): number | null {
    if (text.trim() === '') {
        return null;
    }

    const cents = (parseGermanDecimal(text) ?? NaN) * 100;

    return Math.abs(cents - Math.round(cents)) > 1e-6 ? NaN : Math.round(cents);
}

function save() {
    const amounts = {
        shipping_cost_cents: eurToCents(form.shipping_cost_cents),
        free_shipping_threshold_cents: eurToCents(form.free_shipping_threshold_cents),
    };

    form.clearErrors();
    if (Number.isNaN(amounts.shipping_cost_cents)) {
        form.setError('shipping_cost_cents', 'Enter a EUR amount with at most 2 decimal places (e.g. 4,90).');
    }
    if (Number.isNaN(amounts.free_shipping_threshold_cents)) {
        form.setError(
            'free_shipping_threshold_cents',
            'Enter a EUR amount with at most 2 decimal places (e.g. 50,00).',
        );
    }
    if (form.hasErrors) {
        return;
    }

    form.transform((data) => ({ ...data, ...amounts })).submit(props.country ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function destroy() {
    deletion.delete(url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="w-[calc(100%-2rem)] max-w-lg rounded-xl" @interact-outside.prevent>
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="save">
                <FormField label="Name" for="country-name" :error="form.errors.name">
                    <Input
                        id="country-name"
                        :model-value="form.name"
                        type="text"
                        placeholder="e.g. Germany"
                        maxlength="255"
                        :aria-invalid="form.errors.name ? true : undefined"
                        @update:model-value="update('name', $event)"
                    />
                </FormField>

                <FormField
                    label="Country code"
                    for="country-code"
                    :error="form.errors.code"
                    hint="Two-letter ISO 3166-1 alpha-2 code (e.g. DE, AT, FR)."
                >
                    <Input
                        id="country-code"
                        :model-value="form.code"
                        type="text"
                        maxlength="2"
                        autocapitalize="characters"
                        placeholder="e.g. DE"
                        class="font-mono uppercase"
                        :aria-invalid="form.errors.code ? true : undefined"
                        @update:model-value="update('code', $event)"
                    />
                </FormField>

                <FormField
                    label="Shipping cost (EUR)"
                    for="country-shipping-cost"
                    :error="form.errors.shipping_cost_cents"
                    hint="Gross shipping cost in EUR (enter 0,00 for free shipping)."
                >
                    <Input
                        id="country-shipping-cost"
                        :model-value="form.shipping_cost_cents"
                        type="text"
                        inputmode="decimal"
                        placeholder="e.g. 4,90"
                        :aria-invalid="form.errors.shipping_cost_cents ? true : undefined"
                        @update:model-value="update('shipping_cost_cents', $event)"
                    />
                </FormField>

                <FormField
                    label="Free shipping from (EUR)"
                    for="country-free-threshold"
                    :error="form.errors.free_shipping_threshold_cents"
                    hint="Optional order subtotal from which shipping is free. Leave empty for no free threshold."
                >
                    <Input
                        id="country-free-threshold"
                        :model-value="form.free_shipping_threshold_cents"
                        type="text"
                        inputmode="decimal"
                        placeholder="e.g. 50,00"
                        :aria-invalid="form.errors.free_shipping_threshold_cents ? true : undefined"
                        @update:model-value="update('free_shipping_threshold_cents', $event)"
                    />
                </FormField>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="country">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Country
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete country?"
                            :description="`This removes ${country.name} as a shipping destination. Existing orders are not affected.`"
                            confirm-label="Delete Country"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-country"
                            @confirm="destroy"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Country' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
