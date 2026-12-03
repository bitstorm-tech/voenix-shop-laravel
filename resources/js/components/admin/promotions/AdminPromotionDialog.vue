<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { CheckboxCard } from '@/components/ui/checkbox-card';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useDialogForm } from '@/composables/useDialogForm';
import type { Promotion, PromotionDiscountType } from '@/types/promotion';

const props = defineProps<{
    promotion: Promotion | null;
}>();

const open = defineModel<boolean>('open', { required: true });

const MAX_NAME_LENGTH = 255;
const MAX_COUPON_CODE_LENGTH = 64;
const MAX_PERCENTAGE_DISCOUNT = 100;

// The inputs hold their text as typed; `save` converts it to what the server takes.
const form = useForm({
    name: '',
    discount_type: 'PERCENTAGE' as PromotionDiscountType,
    discount_value: '',
    coupon_code: '',
    starts_at: '',
    ends_at: '',
    usage_limit_total: '',
    usage_limit_per_user: '',
    is_active: true,
});
// A refused save of a locked promotion, and a refused delete, report their reason under `promotion`.
const deletion = useForm<{ promotion?: string }>({});

const isEditMode = computed(() => props.promotion !== null);
const isReadOnly = computed(() => (props.promotion?.redemptions_count ?? 0) > 0);
const configurationLocked = computed(() => isReadOnly.value);
const saving = computed(() => form.processing);
const deleting = computed(() => deletion.processing);
const generalError = computed(
    () => (form.errors as Record<string, string | undefined>).promotion ?? deletion.errors.promotion,
);
const url = computed(() => (props.promotion ? `/admin/promotions/${props.promotion.id}` : '/admin/promotions'));
const title = computed(() => {
    if (isReadOnly.value) {
        return 'Promotion details';
    }

    return isEditMode.value ? 'Edit Promotion' : 'New Promotion';
});
const discountValueLabel = computed(() => (form.discount_type === 'PERCENTAGE' ? 'Discount percent' : 'Fixed amount'));
const discountValueHint = computed(() =>
    form.discount_type === 'PERCENTAGE' ? 'Enter a value from 0.01 to 100.' : 'Enter an amount in EUR.',
);

const discountTypeSelectValue = computed({
    get: () => form.discount_type,
    set: (value: string) => {
        form.discount_type = value as PromotionDiscountType;
        form.clearErrors('discount_value');
    },
});

const { isDeleteDialogOpen } = useDialogForm({
    open,
    // A promotion that became locked since the dialog opened shows its stored values again.
    resetKeys: () => [props.promotion?.id, isReadOnly.value],
    resetForm() {
        form.defaults({
            name: props.promotion?.name ?? '',
            discount_type: props.promotion?.discount_type ?? 'PERCENTAGE',
            discount_value: formatDiscountInput(props.promotion),
            coupon_code: props.promotion?.coupon_code ?? '',
            starts_at: toDateTimeLocalValue(props.promotion?.starts_at ?? null),
            ends_at: toDateTimeLocalValue(props.promotion?.ends_at ?? null),
            usage_limit_total: props.promotion?.usage_limit_total?.toString() ?? '',
            usage_limit_per_user: props.promotion?.usage_limit_per_user?.toString() ?? '',
            is_active: props.promotion?.is_active ?? true,
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function update(field: 'name' | 'coupon_code' | 'discount_value', value: string | number) {
    form[field] = String(value);
    form.clearErrors(field);
}

function savePromotion() {
    const promotion = props.promotion;

    // A locked promotion may only be switched on or off; every other field is sent back unchanged.
    const payload =
        isReadOnly.value && promotion
            ? {
                  name: promotion.name,
                  discount_type: promotion.discount_type,
                  discount_value: promotion.discount_value,
                  coupon_code: promotion.coupon_code,
                  starts_at: promotion.starts_at,
                  ends_at: promotion.ends_at,
                  usage_limit_total: promotion.usage_limit_total,
                  usage_limit_per_user: promotion.usage_limit_per_user,
                  is_active: form.is_active,
              }
            : {
                  ...form.data(),
                  discount_value: parseDiscountValue(),
                  starts_at: fromDateTimeLocalValue(form.starts_at),
                  ends_at: fromDateTimeLocalValue(form.ends_at),
                  usage_limit_total: parseOptionalLimit(form.usage_limit_total),
                  usage_limit_per_user: parseOptionalLimit(form.usage_limit_per_user),
              };

    form.clearErrors();
    if (Number.isNaN(payload.discount_value)) {
        form.setError('discount_value', 'Fixed amount must use at most two decimals.');
        return;
    }

    form.transform(() => payload).submit(isEditMode.value ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function deletePromotion() {
    deletion.delete(url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
        onError: () => (isDeleteDialogOpen.value = false),
    });
}

// Blank stays blank for the server to judge; a fixed amount is sent as whole cents, or NaN.
function parseDiscountValue() {
    const text = form.discount_value.trim().replace(',', '.');
    if (text === '' || form.discount_type === 'PERCENTAGE') {
        return text === '' ? null : Number(text);
    }

    return /^\d+(\.\d{1,2})?$/.test(text) ? Math.round(Number(text) * 100) : NaN;
}

function parseOptionalLimit(text: string) {
    return text.trim() === '' ? null : Number(text);
}

function formatDiscountInput(promotion: Promotion | null) {
    if (!promotion) {
        return '';
    }

    const discountValue = Number(promotion.discount_value);
    if (promotion.discount_type === 'FIXED_AMOUNT') {
        return (discountValue / 100).toFixed(2);
    }

    return discountValue.toString();
}

function toDateTimeLocalValue(value: string | null) {
    if (!value) {
        return '';
    }

    const date = new Date(value);
    if (Number.isNaN(date.getTime())) {
        return '';
    }

    const localDate = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);
    return localDate.toISOString().slice(0, 16);
}

function fromDateTimeLocalValue(value: string) {
    return value ? new Date(value).toISOString() : null;
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent @interact-outside.prevent class="w-[calc(100%-2rem)] max-w-3xl rounded-xl">
            <DialogHeader>
                <DialogTitle>{{ title }}</DialogTitle>
                <DialogDescription class="sr-only"> Create, edit, or inspect a Promotion. </DialogDescription>
            </DialogHeader>

            <form class="space-y-5" @submit.prevent="savePromotion">
                <Alert v-if="generalError" variant="destructive">
                    {{ generalError }}
                </Alert>

                <Alert v-if="isReadOnly" variant="info">
                    This Promotion has redemptions. Only the active state can be changed.
                </Alert>

                <div class="grid gap-5 md:grid-cols-2">
                    <FormField label="Name" for="promotion-name" :error="form.errors.name">
                        <Input
                            id="promotion-name"
                            :model-value="form.name"
                            type="text"
                            placeholder="e.g. Summer campaign"
                            :maxlength="MAX_NAME_LENGTH"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.name ? true : undefined"
                            @update:model-value="update('name', $event)"
                        />
                    </FormField>

                    <FormField label="Promotion Code" for="promotion-coupon-code" :error="form.errors.coupon_code">
                        <Input
                            id="promotion-coupon-code"
                            :model-value="form.coupon_code"
                            type="text"
                            placeholder="e.g. SUMMER10"
                            :maxlength="MAX_COUPON_CODE_LENGTH"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.coupon_code ? true : undefined"
                            @update:model-value="update('coupon_code', $event)"
                        />
                    </FormField>
                </div>

                <div class="grid gap-5 md:grid-cols-2">
                    <FormField label="Discount type" for="promotion-discount-type" :error="form.errors.discount_type">
                        <Select v-model="discountTypeSelectValue" :disabled="saving || deleting || configurationLocked">
                            <SelectTrigger id="promotion-discount-type">
                                <SelectValue placeholder="Select discount type" />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem value="PERCENTAGE">Percentage</SelectItem>
                                <SelectItem value="FIXED_AMOUNT">Fixed amount</SelectItem>
                            </SelectContent>
                        </Select>
                    </FormField>

                    <FormField
                        :label="discountValueLabel"
                        for="promotion-discount-value"
                        :error="form.errors.discount_value"
                        :hint="discountValueHint"
                    >
                        <Input
                            id="promotion-discount-value"
                            :model-value="form.discount_value"
                            type="number"
                            inputmode="decimal"
                            min="0"
                            :max="form.discount_type === 'PERCENTAGE' ? MAX_PERCENTAGE_DISCOUNT : undefined"
                            step="0.01"
                            :placeholder="form.discount_type === 'PERCENTAGE' ? '10' : '5.00'"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.discount_value ? true : undefined"
                            @update:model-value="update('discount_value', $event)"
                        />
                    </FormField>
                </div>

                <div class="grid gap-5 md:grid-cols-2">
                    <FormField label="Starts at" for="promotion-starts-at" :error="form.errors.starts_at">
                        <Input
                            id="promotion-starts-at"
                            v-model="form.starts_at"
                            type="datetime-local"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.starts_at ? true : undefined"
                        />
                    </FormField>

                    <FormField label="Ends at" for="promotion-ends-at" :error="form.errors.ends_at">
                        <Input
                            id="promotion-ends-at"
                            v-model="form.ends_at"
                            type="datetime-local"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.ends_at ? true : undefined"
                        />
                    </FormField>
                </div>

                <div class="grid gap-5 md:grid-cols-2">
                    <FormField
                        label="Total usage limit"
                        for="promotion-total-limit"
                        :error="form.errors.usage_limit_total"
                    >
                        <Input
                            id="promotion-total-limit"
                            v-model="form.usage_limit_total"
                            type="number"
                            inputmode="numeric"
                            min="1"
                            step="1"
                            placeholder="Unlimited"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.usage_limit_total ? true : undefined"
                        />
                    </FormField>

                    <FormField
                        label="Per-user usage limit"
                        for="promotion-user-limit"
                        :error="form.errors.usage_limit_per_user"
                    >
                        <Input
                            id="promotion-user-limit"
                            v-model="form.usage_limit_per_user"
                            type="number"
                            inputmode="numeric"
                            min="1"
                            step="1"
                            placeholder="Unlimited"
                            :disabled="saving || deleting || configurationLocked"
                            :aria-invalid="form.errors.usage_limit_per_user ? true : undefined"
                        />
                    </FormField>
                </div>

                <div class="grid gap-4 md:grid-cols-2">
                    <CheckboxCard
                        id="promotion-is-active"
                        v-model="form.is_active"
                        class="bg-muted/20"
                        content-class="block space-y-1.5"
                        :disabled="saving || deleting"
                    >
                        <span class="block font-medium text-foreground">Active</span>
                        <span class="block text-sm leading-6 text-muted-foreground">
                            Active Promotions can be applied inside their schedule.
                        </span>
                    </CheckboxCard>

                    <div class="rounded-lg border border-border bg-muted/20 px-4 py-3">
                        <p class="text-sm font-medium text-foreground">Redemptions</p>
                        <p class="mt-1 text-sm text-muted-foreground">
                            {{ promotion?.redemptions_count ?? 0 }}
                        </p>
                    </div>
                </div>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="isEditMode && !isReadOnly">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="saving || deleting"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Promotion
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete Promotion?"
                            :description="`This permanently deletes ${form.name || 'this Promotion'}. This action cannot be undone.`"
                            confirm-label="Delete Promotion"
                            :deleting="deleting"
                            confirm-test-id="confirm-delete-promotion"
                            @confirm="deletePromotion"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="saving || deleting" @click="open = false">
                        {{ isReadOnly ? 'Close' : 'Cancel' }}
                    </Button>
                    <Button type="submit" :disabled="saving || deleting">
                        {{ saving ? 'Saving...' : isReadOnly ? 'Save Active State' : 'Save Promotion' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
