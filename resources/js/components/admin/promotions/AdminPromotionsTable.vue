<script setup lang="ts">
import { Eye, Pencil } from 'lucide-vue-next';
import { Badge } from '@/components/ui/badge';
import type { BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { formatAdminStamp } from '@/lib/adminStamp';
import { formatPrice } from '@/lib/formatPrice';
import type { Promotion } from '@/types/promotion';

interface Props {
    promotions: Promotion[];
}

defineProps<Props>();

/** The admin surface is English-only, so number formatting is pinned to one locale. */
const ADMIN_LOCALE = 'en';

const emit = defineEmits<{
    (event: 'edit', promotion: Promotion): void;
}>();

function getStatus(promotion: Promotion): {
    label: string;
    variant: BadgeVariants['variant'];
} {
    return promotion.is_active ? { label: 'Active', variant: 'success' } : { label: 'Inactive', variant: 'warning' };
}

function getLockStatus(promotion: Promotion): {
    label: string;
    variant: BadgeVariants['variant'];
} {
    return isLocked(promotion) ? { label: 'Locked', variant: 'muted' } : { label: 'Editable', variant: 'success' };
}

function formatDiscount(promotion: Promotion) {
    const discountValue = Number(promotion.discount_value);
    if (promotion.discount_type === 'PERCENTAGE') {
        return `${formatDecimal(discountValue)}%`;
    }

    return formatPrice(discountValue);
}

function formatDecimal(value: number) {
    return new Intl.NumberFormat(ADMIN_LOCALE, { maximumFractionDigits: 2 }).format(value);
}

function isLocked(promotion: Promotion) {
    return promotion.redemptions_count > 0;
}

function getActionLabel(promotion: Promotion) {
    return isLocked(promotion) ? `View Promotion ${promotion.name}` : `Edit Promotion ${promotion.name}`;
}
</script>

<template>
    <Card class="overflow-hidden">
        <div class="hidden overflow-x-auto md:block">
            <Table>
                <TableHeader>
                    <TableRow>
                        <TableHead>Name</TableHead>
                        <TableHead>Promotion Code</TableHead>
                        <TableHead>Discount</TableHead>
                        <TableHead>Status</TableHead>
                        <TableHead>Schedule</TableHead>
                        <TableHead>Usage limits</TableHead>
                        <TableHead>Redemptions</TableHead>
                        <TableHead>Lock</TableHead>
                        <TableHead class="text-right">Actions</TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    <TableRow v-for="promotion in promotions" :key="promotion.id">
                        <TableCell class="min-w-48 text-foreground">{{ promotion.name }}</TableCell>
                        <TableCell class="whitespace-nowrap font-mono text-foreground">
                            {{ promotion.coupon_code }}
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ formatDiscount(promotion) }}
                        </TableCell>
                        <TableCell class="whitespace-nowrap">
                            <Badge :variant="getStatus(promotion).variant">
                                {{ getStatus(promotion).label }}
                            </Badge>
                        </TableCell>
                        <TableCell class="min-w-52 text-sm text-muted-foreground">
                            <div>
                                {{ formatAdminStamp(promotion.starts_at) ?? 'No start' }}
                            </div>
                            <div>{{ formatAdminStamp(promotion.ends_at) ?? 'No end' }}</div>
                        </TableCell>
                        <TableCell class="min-w-40 text-sm text-muted-foreground">
                            <div>
                                Total:
                                {{ promotion.usage_limit_total ?? 'Unlimited' }}
                            </div>
                            <div>
                                Per user:
                                {{ promotion.usage_limit_per_user ?? 'Unlimited' }}
                            </div>
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-muted-foreground">
                            {{ promotion.redemptions_count }}
                        </TableCell>
                        <TableCell class="whitespace-nowrap">
                            <Badge :variant="getLockStatus(promotion).variant">
                                {{ getLockStatus(promotion).label }}
                            </Badge>
                        </TableCell>
                        <TableCell class="whitespace-nowrap text-right">
                            <Button
                                variant="outline"
                                size="icon-sm"
                                :aria-label="getActionLabel(promotion)"
                                :title="getActionLabel(promotion)"
                                @click="emit('edit', promotion)"
                            >
                                <Eye v-if="isLocked(promotion)" class="size-4" />
                                <Pencil v-else class="size-4" />
                                <span class="sr-only">
                                    {{ isLocked(promotion) ? 'View' : 'Edit' }}
                                </span>
                            </Button>
                        </TableCell>
                    </TableRow>
                </TableBody>
            </Table>
        </div>

        <div class="divide-y divide-border md:hidden">
            <article
                v-for="promotion in promotions"
                :key="promotion.id"
                class="space-y-4 p-4"
                data-testid="promotion-mobile-card"
            >
                <div class="flex items-start justify-between gap-3">
                    <div class="min-w-0">
                        <h2 class="truncate font-medium text-foreground">{{ promotion.name }}</h2>
                        <p class="mt-1 truncate font-mono text-sm text-muted-foreground">
                            {{ promotion.coupon_code }}
                        </p>
                    </div>
                    <Button
                        variant="outline"
                        size="icon-sm"
                        class="shrink-0"
                        :aria-label="getActionLabel(promotion)"
                        :title="getActionLabel(promotion)"
                        @click="emit('edit', promotion)"
                    >
                        <Eye v-if="isLocked(promotion)" class="size-4" />
                        <Pencil v-else class="size-4" />
                    </Button>
                </div>

                <div class="flex flex-wrap gap-2">
                    <Badge :variant="getStatus(promotion).variant">
                        {{ getStatus(promotion).label }}
                    </Badge>
                    <Badge :variant="getLockStatus(promotion).variant">
                        {{ getLockStatus(promotion).label }}
                    </Badge>
                </div>

                <dl class="grid grid-cols-2 gap-x-4 gap-y-3 text-sm">
                    <div>
                        <dt class="text-muted-foreground">Discount</dt>
                        <dd class="mt-0.5 font-medium text-foreground">{{ formatDiscount(promotion) }}</dd>
                    </div>
                    <div>
                        <dt class="text-muted-foreground">Redemptions</dt>
                        <dd class="mt-0.5 font-medium text-foreground">{{ promotion.redemptions_count }}</dd>
                    </div>
                    <div class="col-span-2">
                        <dt class="text-muted-foreground">Schedule</dt>
                        <dd class="mt-0.5 text-foreground">
                            {{ formatAdminStamp(promotion.starts_at) ?? 'No start' }}
                            <span aria-hidden="true">–</span>
                            {{ formatAdminStamp(promotion.ends_at) ?? 'No end' }}
                        </dd>
                    </div>
                    <div class="col-span-2">
                        <dt class="text-muted-foreground">Usage limits</dt>
                        <dd class="mt-0.5 text-foreground">
                            Total:
                            {{ promotion.usage_limit_total ?? 'Unlimited' }}
                            <span aria-hidden="true">·</span>
                            Per user:
                            {{ promotion.usage_limit_per_user ?? 'Unlimited' }}
                        </dd>
                    </div>
                </dl>
            </article>
        </div>
    </Card>
</template>
