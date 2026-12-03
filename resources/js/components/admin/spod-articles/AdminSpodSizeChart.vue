<script setup lang="ts">
import { computed } from 'vue';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { sortSizes } from '@/lib/spodImages';
import type { SpodSizeMeasurements } from '@/types/spodArticle';

/** The partner's measurements of a SPOD article: one row per size, one column per letter, in centimetres. */
const props = defineProps<{
    measurements: readonly SpodSizeMeasurements[];
}>();

const rows = computed(() => {
    const bySize = new Map(props.measurements.map((entry) => [entry.size, entry.measurements]));
    return sortSizes([...bySize.keys()]).map((size) => ({
        size,
        values: new Map((bySize.get(size) ?? []).map((item) => [item.name, Number(item.value_mm)])),
    }));
});

/** One column per measurement name, in the order it first appears down the sorted sizes. */
const columns = computed(() => [...new Set(rows.value.flatMap((row) => [...row.values.keys()]))]);

const CENTIMETRES = new Intl.NumberFormat('en', { maximumFractionDigits: 1 });

function formatCm(valueMm: number | undefined): string {
    return valueMm === undefined ? '–' : CENTIMETRES.format(valueMm / 10);
}
</script>

<template>
    <Table data-testid="size-chart-table">
        <TableHeader>
            <TableRow>
                <TableHead scope="col" class="px-2 py-1.5">Size</TableHead>
                <TableHead v-for="column in columns" :key="column" scope="col" class="px-2 py-1.5 text-right">
                    {{ column }} (cm)
                </TableHead>
            </TableRow>
        </TableHeader>
        <TableBody>
            <TableRow v-for="row in rows" :key="row.size">
                <TableCell class="px-2 py-1.5">{{ row.size }}</TableCell>
                <TableCell v-for="column in columns" :key="column" class="px-2 py-1.5 text-right tabular-nums">
                    {{ formatCm(row.values.get(column)) }}
                </TableCell>
            </TableRow>
        </TableBody>
    </Table>
</template>
