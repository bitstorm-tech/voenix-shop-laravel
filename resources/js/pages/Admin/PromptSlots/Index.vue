<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { Plus } from 'lucide-vue-next';
import AdminPromptSlotDialog from '@/components/admin/prompts/slots/AdminPromptSlotDialog.vue';
import AdminPromptSlotGroups from '@/components/admin/prompts/slots/AdminPromptSlotGroups.vue';
import AdminPromptSlotVariantDialog from '@/components/admin/prompts/slots/AdminPromptSlotVariantDialog.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { PromptSlot, PromptSlotVariant } from '@/types/promptSlot';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    slots: PromptSlot[];
    variants: PromptSlotVariant[];
}>();

const isSlotDialogOpen = shallowRef(false);
const selectedSlot = shallowRef<PromptSlot | null>(null);
const isSlotVariantDialogOpen = shallowRef(false);
const selectedSlotVariant = shallowRef<PromptSlotVariant | null>(null);
const variantSlot = shallowRef<PromptSlot | null>(null);

const variantsBySlotId = computed(() =>
    props.variants.reduce<Record<number, PromptSlotVariant[]>>((groups, variant) => {
        (groups[variant.prompt_slot_id] ??= []).push(variant);
        return groups;
    }, {}),
);

const canDeleteSelectedSlot = computed(
    () => !selectedSlot.value || !variantsBySlotId.value[selectedSlot.value.id]?.length,
);

function openSlotDialog(slot: PromptSlot | null) {
    selectedSlot.value = slot;
    isSlotDialogOpen.value = true;
}

function openNewSlotVariantDialog(slot: PromptSlot) {
    variantSlot.value = slot;
    selectedSlotVariant.value = null;
    isSlotVariantDialogOpen.value = true;
}

function openSlotVariantDialog(variant: PromptSlotVariant) {
    variantSlot.value = props.slots.find((slot) => slot.id === variant.prompt_slot_id) ?? null;
    selectedSlotVariant.value = variant;
    isSlotVariantDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Prompt Slots" breakpoint="lg">
            <template #actions>
                <Button type="button" size="sm" @click="openSlotDialog(null)">
                    <Plus class="size-4" />
                    New Slot
                </Button>
            </template>
        </AdminPageHeader>

        <Card v-if="slots.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No prompt slots found.
        </Card>

        <AdminPromptSlotGroups
            v-else
            :slots="slots"
            :variants-by-slot-id="variantsBySlotId"
            @edit-slot="openSlotDialog"
            @delete-slot="openSlotDialog"
            @add-variant="openNewSlotVariantDialog"
            @edit-variant="openSlotVariantDialog"
            @delete-variant="openSlotVariantDialog"
        />

        <AdminPromptSlotDialog
            v-model:open="isSlotDialogOpen"
            :slot-item="selectedSlot"
            :can-delete="canDeleteSelectedSlot"
            :delete-disabled-reason="canDeleteSelectedSlot ? null : 'Remove variants first.'"
        />

        <AdminPromptSlotVariantDialog
            v-model:open="isSlotVariantDialogOpen"
            :slot-variant="selectedSlotVariant"
            :slot-item="variantSlot"
        />
    </section>
</template>
