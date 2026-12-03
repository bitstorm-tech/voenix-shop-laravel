<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { Plus } from 'lucide-vue-next';
import AdminPromotionDialog from '@/components/admin/promotions/AdminPromotionDialog.vue';
import AdminPromotionsTable from '@/components/admin/promotions/AdminPromotionsTable.vue';
import AdminPageHeader from '@/components/admin/shared/AdminPageHeader.vue';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { Promotion } from '@/types/promotion';

defineOptions({ layout: AdminLayout });

const props = defineProps<{
    promotions: Promotion[];
}>();

const isPromotionDialogOpen = shallowRef(false);
const selectedPromotionId = shallowRef<number | null>(null);
// Follows the reloaded props, so a promotion locked by a redemption in the meantime opens as locked.
const selectedPromotion = computed(
    () => props.promotions.find((promotion) => promotion.id === selectedPromotionId.value) ?? null,
);

function open(promotion: Promotion | null) {
    selectedPromotionId.value = promotion?.id ?? null;
    isPromotionDialogOpen.value = true;
}
</script>

<template>
    <section class="space-y-4">
        <AdminPageHeader title="Promotions" breakpoint="lg">
            <template #actions>
                <Button size="sm" @click="open(null)">
                    <Plus class="size-4" />
                    New Promotion
                </Button>
            </template>
        </AdminPageHeader>

        <Card v-if="promotions.length === 0" class="px-4 py-12 text-center text-sm text-muted-foreground">
            No promotions found.
        </Card>

        <AdminPromotionsTable v-else :promotions="promotions" @edit="open" />

        <AdminPromotionDialog v-model:open="isPromotionDialogOpen" :promotion="selectedPromotion" />
    </section>
</template>
