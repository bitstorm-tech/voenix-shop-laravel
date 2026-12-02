<script setup lang="ts">
import AdminPromptSlotGroup from './AdminPromptSlotGroup.vue';
import { useExpandableItems } from '@/composables/useExpandableItems';
import type { PromptSlot, PromptSlotVariant } from '@/types/promptSlot';

interface Props {
    slots: PromptSlot[];
    variantsBySlotId: Record<number, PromptSlotVariant[]>;
}

defineProps<Props>();

const emit = defineEmits<{
    (event: 'editSlot', slot: PromptSlot): void;
    (event: 'deleteSlot', slot: PromptSlot): void;
    (event: 'addVariant', slot: PromptSlot): void;
    (event: 'editVariant', variant: PromptSlotVariant): void;
    (event: 'deleteVariant', variant: PromptSlotVariant): void;
}>();

const { isExpanded: isSlotExpanded, setExpanded: setSlotExpanded } = useExpandableItems<number>();
</script>

<template>
    <div class="space-y-3">
        <AdminPromptSlotGroup
            v-for="promptSlot in slots"
            :key="promptSlot.id"
            :slot-item="promptSlot"
            :variants="variantsBySlotId[promptSlot.id] ?? []"
            :expanded="isSlotExpanded(promptSlot.id)"
            @update:expanded="setSlotExpanded(promptSlot.id, $event)"
            @edit-slot="emit('editSlot', $event)"
            @delete-slot="emit('deleteSlot', $event)"
            @add-variant="emit('addVariant', $event)"
            @edit-variant="emit('editVariant', $event)"
            @delete-variant="emit('deleteVariant', $event)"
        />
    </div>
</template>
