<script setup lang="ts">
import { computed, watch } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { orderNumber, SHIPPING_CARRIER_LABELS, SHIPPING_CARRIERS, type ShippingCarrier } from '@/types/production';

/**
 * Shared by the two surfaces that report a shipment: a supplier for its own job, and an
 * administrator on a supplier's behalf. It asks for the least it needs, the job and its order, and
 * takes the supplier name only as the optional extra the admin surface has.
 */
const props = withDefaults(
    defineProps<{
        job: { job_id: number; order_id: number } | null;
        supplierName?: string | null;
    }>(),
    { supplierName: null },
);

const open = defineModel<boolean>('open', { required: true });

/** The select needs a value for "not stated"; the request has no carrier at all in that case. */
const UNSPECIFIED_CARRIER = 'unspecified';

const form = useForm({ carrier: UNSPECIFIED_CARRIER as string, tracking_number: '' });

const title = computed(() => (props.job ? `Ship ${orderNumber(props.job.order_id)}` : 'Ship production job'));

watch(open, (isOpen) => {
    if (isOpen) {
        form.reset();
        form.clearErrors();
    }
});

function confirmShipment() {
    if (form.processing || props.job === null) {
        return;
    }

    // Shipping is not repeatable, and the server answers a job in another state with a notice at
    // the list, so the dialog closes on every answer that is not a field error.
    form.transform((data) => ({
        carrier: data.carrier === UNSPECIFIED_CARRIER ? null : (data.carrier as ShippingCarrier),
        tracking_number: data.tracking_number.trim() === '' ? null : data.tracking_number.trim(),
    })).post(`/production-jobs/${props.job.job_id}/shipment`, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent @interact-outside.prevent class="w-[calc(100%-2rem)] max-w-lg rounded-xl">
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
                <DialogDescription>
                    <template v-if="supplierName">
                        You are reporting this shipment on behalf of {{ supplierName }}.
                    </template>
                    Marking this job as shipped cannot be undone, and the customer is notified by e-mail right away.
                    Only confirm once the package is actually on its way.
                </DialogDescription>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="confirmShipment">
                <div class="space-y-2">
                    <Label for="ship-carrier">Carrier</Label>
                    <Select v-model="form.carrier" :disabled="form.processing">
                        <SelectTrigger id="ship-carrier">
                            <SelectValue placeholder="Select carrier" />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectItem :value="UNSPECIFIED_CARRIER">Not stated</SelectItem>
                            <SelectItem v-for="option in SHIPPING_CARRIERS" :key="option" :value="option">
                                {{ SHIPPING_CARRIER_LABELS[option] }}
                            </SelectItem>
                        </SelectContent>
                    </Select>
                    <p v-if="form.errors.carrier" class="text-sm text-destructive">{{ form.errors.carrier }}</p>
                    <p v-else class="text-sm text-muted-foreground">
                        Optional. The tracking link of the customer's e-mail is built from the carrier.
                    </p>
                </div>

                <div class="space-y-2">
                    <Label for="ship-tracking-number">Tracking number</Label>
                    <Input
                        id="ship-tracking-number"
                        v-model="form.tracking_number"
                        type="text"
                        maxlength="128"
                        :disabled="form.processing"
                        :aria-invalid="form.errors.tracking_number ? true : undefined"
                    />
                    <p v-if="form.errors.tracking_number" class="text-sm text-destructive">
                        {{ form.errors.tracking_number }}
                    </p>
                    <p v-else class="text-sm text-muted-foreground">
                        Optional. Leave it empty if the package has no number.
                    </p>
                </div>

                <DialogFooter class="gap-2">
                    <Button type="button" variant="outline" :disabled="form.processing" @click="open = false">
                        Cancel
                    </Button>
                    <Button type="submit" :disabled="form.processing" data-testid="confirm-ship">
                        {{ form.processing ? 'Marking as shipped...' : 'Mark as shipped' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
