<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue';
import { ChevronDown } from 'lucide-vue-next';
import { Alert } from '@/components/ui/alert';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import type { SpodEnvironment, SpodSyncProgress, SpodSyncState } from '@/types/productionDestination';

/** What a destination's running catalog sync has done so far, or what its last one did. */
const props = defineProps<{
    destinationId: number;
    environment: SpodEnvironment | null;
    state: SpodSyncState;
}>();

const progress = computed(() => props.state.progress);
const report = computed(() => props.state.report);
/** The lists the panel shows: the running sync's so far, otherwise the last report's. */
const shown = computed(() => progress.value ?? report.value);

/** The articles whose print frame the run could not measure; they cannot be activated. */
const uncalibratedArticleIds = computed(() =>
    (shown.value?.warnings ?? []).flatMap((warning) =>
        warning.code === 'CALIBRATION_FAILED' && warning.spreadconnect_article_id !== null
            ? [warning.spreadconnect_article_id]
            : [],
    ),
);

const showWarnings = shallowRef(false);

// The warnings belong to one run; a new run starts collapsed.
watch(
    () => shown.value?.started_at,
    () => (showWarnings.value = false),
);

function progressText(running: SpodSyncProgress): string {
    const started = new Date(running.started_at).toLocaleTimeString('en');
    switch (running.phase) {
        case 'LISTING':
            return `Reading the article list from Spreadconnect... (started ${started})`;
        case 'ARTICLES':
            return `Article ${running.processed_articles + 1} of ${running.fetched_articles}: ${running.current_article ?? ''} (started ${started})`;
        case 'SWEEPING':
            return `Deactivating articles Spreadconnect no longer lists... (started ${started})`;
    }
}

function progressPercent(running: SpodSyncProgress): number {
    if (running.phase === 'SWEEPING') {
        return 100;
    }
    return running.fetched_articles === 0
        ? 0
        : Math.round((running.processed_articles / running.fetched_articles) * 100);
}
</script>

<template>
    <div v-if="shown" class="space-y-2 text-sm" :data-testid="`destination-sync-report-${destinationId}`">
        <template v-if="progress">
            <p class="text-foreground" :data-testid="`destination-sync-progress-${destinationId}`">
                {{ progressText(progress) }}
            </p>
            <div
                class="h-1.5 overflow-hidden rounded-full bg-muted"
                role="progressbar"
                aria-label="Sync progress"
                :aria-valuenow="progressPercent(progress)"
                aria-valuemin="0"
                aria-valuemax="100"
            >
                <div class="h-full bg-primary transition-[width]" :style="{ width: `${progressPercent(progress)}%` }" />
            </div>
        </template>

        <Alert v-else-if="report?.status === 'FAILED'" variant="destructive">
            The catalog could not be read to the end, so nothing was written. Reason: {{ report.failure ?? 'UNKNOWN' }}
        </Alert>

        <Alert v-else-if="report?.status === 'STOPPED'" variant="destructive">
            The sync stopped without a report; see the backend log.
        </Alert>

        <p v-else-if="report" class="text-muted-foreground">
            Read {{ report.fetched_articles }} articles from {{ report.environment ?? environment }}.
        </p>

        <Alert
            v-if="uncalibratedArticleIds.length > 0"
            variant="destructive"
            :data-testid="`destination-sync-calibration-failed-${destinationId}`"
        >
            The print frame of these articles could not be measured, so they cannot be activated:
            {{ uncalibratedArticleIds.join(', ') }}
        </Alert>

        <div class="flex flex-wrap gap-x-4 gap-y-1 text-foreground">
            <span>Created {{ shown.created.length }}</span>
            <span>Updated {{ shown.updated.length }}</span>
            <span>Unchanged {{ shown.unchanged.length }}</span>
            <span>Deactivated {{ shown.deactivated.length }}</span>
            <span>Failed {{ shown.failed.length }}</span>
        </div>

        <ul
            v-if="shown.created.length + shown.updated.length > 0"
            class="space-y-1 text-muted-foreground"
            :data-testid="`destination-sync-hotspots-${destinationId}`"
        >
            <li v-for="line in [...shown.created, ...shown.updated]" :key="line.spreadconnect_article_id">
                <span class="font-medium text-foreground">{{ line.name }}</span>
                · {{ line.spreadconnect_article_id }} · hotspot
                {{ line.hotspot ?? 'none (print frame not measured)' }}
            </li>
        </ul>

        <Collapsible v-if="shown.warnings.length > 0" v-slot="{ open }" v-model:open="showWarnings">
            <CollapsibleTrigger
                type="button"
                class="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground"
                :data-testid="`destination-sync-warnings-toggle-${destinationId}`"
            >
                <ChevronDown class="size-4 transition-transform" :class="{ 'rotate-180': open }" />
                {{ open ? 'Hide' : 'Show' }} {{ shown.warnings.length }} warnings
            </CollapsibleTrigger>
            <CollapsibleContent>
                <ul
                    class="mt-2 space-y-1 text-muted-foreground"
                    :data-testid="`destination-sync-warnings-${destinationId}`"
                >
                    <li v-for="(warning, index) in shown.warnings" :key="index">
                        <span class="font-medium text-foreground">{{ warning.code }}</span>
                        <span v-if="warning.spreadconnect_article_id"> · {{ warning.spreadconnect_article_id }}</span>
                        · {{ warning.detail }}
                    </li>
                </ul>
            </CollapsibleContent>
        </Collapsible>
    </div>
</template>
