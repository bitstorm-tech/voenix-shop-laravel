<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { computed, watch } from 'vue';
import { EditorStateMessage, ProductEditor, toEditorArticle, toEditorArticleVariant } from '@/components/shop/editor';
import ShopLayout from '@/layouts/ShopLayout.vue';
import { findArticle } from '@/lib/catalog';
import { useEditorStore } from '@/stores/shop/editor';
import type { ShopArticle } from '@/types/shop';

defineOptions({ layout: ShopLayout });

const props = defineProps<{
    articles: ShopArticle[];
}>();

const page = usePage();
const editorStore = useEditorStore();

type EditorRouteState = 'guard' | 'missing' | 'invalid' | 'ready';

// The draft lives in the browser, so its id comes from the page's own URL: `/editor/{draft}`.
const routeDraftId = computed(() => {
    const draftId = page.url.split('?')[0]!.split('/')[2];
    return draftId ? decodeURIComponent(draftId) : null;
});

const routeDraft = computed(() => {
    const draftId = routeDraftId.value;
    if (!draftId) return null;

    return editorStore.drafts.find((draft) => draft.id === draftId) ?? null;
});

const catalogArticle = computed(() => {
    const draft = routeDraft.value;
    if (!draft) return null;

    return findArticle(props.articles, draft.articleType, draft.articleId) ?? null;
});

const readyModel = computed(() => {
    const draft = routeDraft.value;
    const shopArticle = catalogArticle.value;
    if (!draft || !shopArticle) return null;
    const variant = toEditorArticleVariant(shopArticle, draft.variantId);
    if (!variant) return null;

    return { draft, article: toEditorArticle(shopArticle), variant };
});

const routeState = computed<EditorRouteState>(() => {
    if (!routeDraftId.value) return 'guard';
    if (!routeDraft.value) return 'missing';
    if (!readyModel.value) return 'invalid';

    return 'ready';
});

watch(routeDraftId, (draftId) => editorStore.selectDraft(draftId), { immediate: true });
</script>

<template>
    <section class="mx-auto w-full max-w-[96rem] px-4 pb-16 pt-4 md:px-6 md:pb-20 md:pt-6">
        <ProductEditor
            v-if="routeState === 'ready' && readyModel"
            :draft="readyModel.draft"
            :article="readyModel.article"
            :variant="readyModel.variant"
        />
        <EditorStateMessage v-else-if="routeState !== 'ready'" :state="routeState" />
    </section>
</template>
