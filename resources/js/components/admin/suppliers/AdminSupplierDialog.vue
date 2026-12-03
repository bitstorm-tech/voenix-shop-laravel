<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { useDialogForm } from '@/composables/useDialogForm';
import type { Country } from '@/types/country';
import type { Supplier } from '@/types/supplier';

const props = defineProps<{
    supplier: Supplier | null;
    countries: Country[];
}>();

const open = defineModel<boolean>('open', { required: true });

type TextField = Exclude<keyof Supplier, 'id' | 'country_id' | 'country' | 'logins'>;

interface Field {
    key: TextField;
    label: string;
    type?: string;
    autocomplete?: string;
    placeholder?: string;
    wide?: boolean;
}

const sections: { legend: string; columns: string; fields: Field[] }[] = [
    {
        legend: 'Contact person',
        columns: 'md:grid-cols-3',
        fields: [
            { key: 'title', label: 'Title', placeholder: 'Ms.' },
            { key: 'first_name', label: 'First name' },
            { key: 'last_name', label: 'Last name' },
        ],
    },
    {
        legend: 'Address',
        columns: 'md:grid-cols-2',
        fields: [
            { key: 'street', label: 'Street', autocomplete: 'address-line1' },
            { key: 'house_number', label: 'House number', autocomplete: 'address-line2' },
            { key: 'postal_code', label: 'Postal code', autocomplete: 'postal-code' },
            { key: 'city', label: 'City', autocomplete: 'address-level2' },
        ],
    },
    {
        legend: 'Contact',
        columns: 'md:grid-cols-2',
        fields: [
            { key: 'phone_number1', label: 'Phone 1', type: 'tel', autocomplete: 'tel' },
            { key: 'phone_number2', label: 'Phone 2', type: 'tel' },
            { key: 'phone_number3', label: 'Phone 3', type: 'tel' },
            { key: 'email', label: 'Email', type: 'email', autocomplete: 'email' },
            { key: 'website', label: 'Website', type: 'url', placeholder: 'https://example.com', wide: true },
        ],
    },
];

const emptyForm = {
    name: '',
    title: '',
    first_name: '',
    last_name: '',
    street: '',
    house_number: '',
    city: '',
    postal_code: '',
    country_id: '',
    phone_number1: '',
    phone_number2: '',
    phone_number3: '',
    email: '',
    website: '',
};

// Every field holds text as typed; the server turns blank text into null.
const form = useForm({ ...emptyForm });
const deletion = useForm<{ supplier?: string }>({});

const title = computed(() => (props.supplier ? 'Edit Supplier' : 'New Supplier'));
const url = computed(() => (props.supplier ? `/admin/suppliers/${props.supplier.id}` : '/admin/suppliers'));
const busy = computed(() => form.processing || deletion.processing);

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.supplier?.id],
    resetForm() {
        const supplier = props.supplier;
        const values = Object.fromEntries(
            Object.keys(emptyForm).map((key) => [key, String(supplier?.[key as keyof typeof emptyForm] ?? '')]),
        ) as typeof emptyForm;

        form.defaults(values);
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function save() {
    form.transform((data) => ({ ...data, country_id: data.country_id === '' ? null : Number(data.country_id) })).submit(
        props.supplier ? 'put' : 'post',
        url.value,
        {
            preserveScroll: true,
            onSuccess: () => (open.value = false),
        },
    );
}

function destroy() {
    deletion.delete(url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
        onError: () => (isDeleteDialogOpen.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent
            class="max-h-[calc(100dvh-2rem)] w-[calc(100%-2rem)] max-w-3xl overflow-y-auto rounded-xl"
            @interact-outside.prevent
        >
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-6" @submit.prevent="save">
                <fieldset class="space-y-4">
                    <legend class="text-base font-semibold text-foreground">Company</legend>
                    <FormField label="Name" for="supplier-name" :error="form.errors.name">
                        <Input
                            id="supplier-name"
                            v-model="form.name"
                            type="text"
                            placeholder="Supplier name"
                            maxlength="255"
                            :aria-invalid="form.errors.name ? true : undefined"
                        />
                    </FormField>
                </fieldset>

                <fieldset
                    v-for="section in sections"
                    :key="section.legend"
                    class="space-y-4 border-t border-border pt-5"
                >
                    <legend class="text-base font-semibold text-foreground">{{ section.legend }}</legend>
                    <div class="grid gap-4" :class="section.columns">
                        <FormField
                            v-for="field in section.fields"
                            :key="field.key"
                            :label="field.label"
                            :for="`supplier-${field.key}`"
                            :error="form.errors[field.key]"
                            :class="{ 'md:col-span-2': field.wide }"
                        >
                            <Input
                                :id="`supplier-${field.key}`"
                                v-model="form[field.key]"
                                :type="field.type ?? 'text'"
                                :autocomplete="field.autocomplete"
                                :placeholder="field.placeholder"
                                :maxlength="field.key === 'postal_code' ? 20 : 255"
                                :aria-invalid="form.errors[field.key] ? true : undefined"
                            />
                        </FormField>

                        <FormField
                            v-if="section.legend === 'Address'"
                            label="Country"
                            for="supplier-country"
                            class="md:col-span-2"
                            :error="form.errors.country_id"
                            hint="Optional country assignment."
                        >
                            <select
                                id="supplier-country"
                                v-model="form.country_id"
                                class="flex h-9 w-full rounded-md border border-input bg-transparent px-3 py-1 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                                :aria-invalid="form.errors.country_id ? true : undefined"
                            >
                                <option value="">No country</option>
                                <option v-for="country in countries" :key="country.id" :value="String(country.id)">
                                    {{ country.name }} ({{ country.code }})
                                </option>
                            </select>
                        </FormField>
                    </div>
                </fieldset>

                <Alert v-if="deletion.errors.supplier" variant="destructive">
                    {{ deletion.errors.supplier }}
                </Alert>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="supplier">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Supplier
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete supplier?"
                            :description="`This permanently deletes ${supplier.name}. This action cannot be undone.`"
                            confirm-label="Delete Supplier"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-supplier"
                            @confirm="destroy"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Supplier' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
