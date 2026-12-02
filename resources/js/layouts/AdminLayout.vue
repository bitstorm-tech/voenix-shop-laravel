<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { LogOut } from 'lucide-vue-next';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';

const page = usePage<{ auth?: { user: { email: string } | null } }>();
</script>

<template>
    <div class="min-h-dvh bg-muted/30 text-foreground">
        <main class="px-4 py-4 sm:px-6 lg:px-8 lg:py-6">
            <div class="mb-4 flex items-center justify-end gap-3">
                <p class="truncate text-sm text-muted-foreground">{{ page.props.auth?.user?.email }}</p>
                <Button as-child variant="outline" size="sm">
                    <Link href="/logout" method="post" as="button">
                        <LogOut class="size-4" />
                        Logout
                    </Link>
                </Button>
            </div>

            <Alert v-if="typeof page.flash.toast === 'string'" variant="info" role="status" class="mb-4 bg-background">
                {{ page.flash.toast }}
            </Alert>

            <slot />
        </main>
    </div>
</template>
