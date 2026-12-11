<script setup lang="ts">
import { computed, watch } from 'vue';
import { useForm } from '@inertiajs/vue3';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Textarea } from '@/components/ui/textarea';

/** Moves an order by hand. The reason is mandatory and lands in the order history. */
const props = defineProps<{ orderId: number; status: 'PAID' | 'CANCELLED' }>();

const open = defineModel<boolean>('open', { required: true });

const MAX_NOTE_LENGTH = 1000;

// `status` is sent from the prop, the field only carries the server's refusal back.
const form = useForm({ status: props.status, note: '' });

const copy = computed(() =>
    props.status === 'PAID'
        ? {
              title: 'Mark order as paid?',
              description:
                  'The order becomes PAID: its coupon is redeemed, production is requested, and the customer gets the order confirmation. If a Mollie payment is still open, the shop tries to cancel it.',
              confirm: 'Mark as paid',
          }
        : {
              title: 'Cancel order?',
              description:
                  'The order becomes CANCELLED: its coupon reservation is released, production stops, and the shop tries to cancel any open Mollie payment. Work already handed to a supplier is not taken back, and a paid amount has to be refunded in Mollie.',
              confirm: 'Cancel order',
          },
);

watch(open, (isOpen) => {
    if (isOpen) {
        form.reset();
        form.clearErrors();
    }
});

function confirm() {
    if (form.processing) {
        return;
    }
    if (form.note.trim() === '') {
        form.setError('note', 'A reason is required.');
        return;
    }

    form.transform((data) => ({ status: props.status, note: data.note.trim() })).post(
        `/admin/orders/${props.orderId}/status`,
        { preserveScroll: true, onSuccess: () => (open.value = false) },
    );
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent class="w-[calc(100%-2rem)] max-w-lg rounded-xl">
            <DialogHeader>
                <DialogTitle>{{ copy.title }}</DialogTitle>
                <DialogDescription>{{ copy.description }}</DialogDescription>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="confirm">
                <Alert v-if="form.errors.status" variant="destructive">{{ form.errors.status }}</Alert>

                <FormField
                    label="Reason"
                    for="order-status-note"
                    :error="form.errors.note"
                    hint="Required. Stored in the order history."
                >
                    <Textarea
                        id="order-status-note"
                        v-model="form.note"
                        rows="4"
                        :maxlength="MAX_NOTE_LENGTH"
                        :aria-invalid="form.errors.note ? true : undefined"
                        @update:model-value="form.clearErrors('note')"
                    />
                </FormField>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <Button type="button" variant="outline" :disabled="form.processing" @click="open = false">
                        Back
                    </Button>
                    <Button
                        type="submit"
                        :variant="status === 'CANCELLED' ? 'destructive' : 'default'"
                        :disabled="form.processing"
                    >
                        {{ form.processing ? 'Saving...' : copy.confirm }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
