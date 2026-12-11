<script setup lang="ts">
import { Head, Link, usePage } from '@inertiajs/vue3';
import { useI18n } from 'vue-i18n';
import { Button } from '@/components/ui/button';
import { canRetryRead, failedRead, retryRead } from '@/stores/shop/navigation';

const props = defineProps<{
    error: {
        status: number;
        message: string;
    };
}>();

const { t } = useI18n();
const page = usePage();
const canRetry = props.error.status >= 500 && canRetryRead(new URL(page.url, 'http://localhost').pathname);
const isNotFound = props.error.status === 404;
// The server's reason phrase is English, so only the status code comes from it.
const heading = isNotFound ? t('notFound.title') : t('errorPage.title');

function retry() {
    retryRead(failedRead.value ?? new URL(window.location.href));
}

function goBack() {
    window.history.back();
}
</script>

<template>
    <Head :title="`${heading} | Voenix`" />
    <div class="flex min-h-screen items-center justify-center bg-gradient-to-br from-background to-muted p-8">
        <div class="max-w-lg text-center">
            <h1 class="m-0 text-[6rem] leading-none font-bold text-foreground">{{ error.status }}</h1>
            <h2 class="my-4 text-3xl text-foreground">{{ heading }}</h2>
            <p v-if="isNotFound" class="mb-8 text-lg text-muted-foreground">{{ t('notFound.text') }}</p>

            <p v-if="failedRead" role="alert" class="mb-4">{{ t('errorPage.readFailed') }}</p>
            <div class="flex flex-wrap justify-center gap-4">
                <Button v-if="canRetry" @click="retry()">
                    {{ t('errorPage.retry') }}
                </Button>
                <Button variant="outline" @click="goBack">{{ t('notFound.back') }}</Button>
                <Button as-child>
                    <Link href="/">{{ t('notFound.home') }}</Link>
                </Button>
            </div>
        </div>
    </div>
</template>
