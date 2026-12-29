<script setup lang="ts">
import { computed } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { LogOut, Package } from 'lucide-vue-next';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';

const page = usePage<{ auth?: { user: { email: string } | null }; supplier_name?: string }>();

/** Only a label: the server decides what this login may read on every single request. */
const supplierName = computed(() => page.props.supplier_name ?? 'Supplier');
const userLabel = computed(() => page.props.auth?.user?.email ?? 'Supplier login');
</script>

<template>
    <div class="min-h-dvh bg-muted/30 text-foreground">
        <header class="border-b border-border bg-background">
            <div
                class="mx-auto flex max-w-5xl flex-col gap-3 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-6"
            >
                <div class="flex items-center gap-3">
                    <span class="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                        <Package class="size-4" />
                    </span>
                    <div class="min-w-0">
                        <p class="truncate text-sm font-semibold text-foreground">{{ supplierName }}</p>
                        <p class="text-xs text-muted-foreground">Voenix fulfillment</p>
                    </div>
                </div>

                <div class="flex items-center gap-3">
                    <p class="hidden truncate text-sm text-muted-foreground sm:block">{{ userLabel }}</p>
                    <Button as-child variant="outline" size="sm">
                        <Link href="/logout" method="post" as="button">
                            <LogOut class="size-4" />
                            Logout
                        </Link>
                    </Button>
                </div>
            </div>

            <nav class="mx-auto flex max-w-5xl gap-1 px-4 pb-2 sm:px-6" aria-label="Supplier navigation">
                <Link
                    href="/supplier/production-jobs"
                    class="rounded-md bg-muted px-3 py-1.5 text-sm font-medium text-foreground"
                >
                    Production jobs
                </Link>
            </nav>
        </header>

        <main class="mx-auto max-w-5xl px-4 py-6 sm:px-6">
            <p class="mb-4 truncate text-sm text-muted-foreground sm:hidden">{{ userLabel }}</p>
            <Alert v-if="page.props.notice" variant="warning" role="status" class="mb-4 bg-background">
                {{ page.props.notice }}
            </Alert>
            <Alert v-if="typeof page.flash.toast === 'string'" variant="info" role="status" class="mb-4 bg-background">
                {{ page.flash.toast }}
            </Alert>
            <slot />
        </main>
    </div>
</template>
