<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import { House, LogOut, Menu, Shield } from 'lucide-vue-next';
import { computed, shallowRef } from 'vue';
import AdminNavigation from '@/components/admin/AdminNavigation.vue';
import { adminNavigationItems } from '@/components/admin/adminNavigation';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    Sheet,
    SheetClose,
    SheetContent,
    SheetDescription,
    SheetHeader,
    SheetTitle,
    SheetTrigger,
} from '@/components/ui/sheet';

const page = usePage<{ auth?: { user: { email: string } | null }; notice?: string | null }>();

const mobileNavOpen = shallowRef(false);

const userLabel = computed(() => page.props.auth?.user?.email ?? 'Admin user');

function closeMobileNav() {
    mobileNavOpen.value = false;
}
</script>

<template>
    <div class="min-h-dvh bg-muted/30 text-foreground">
        <div class="flex min-h-dvh">
            <aside
                class="hidden h-dvh w-72 shrink-0 border-r border-border bg-background lg:sticky lg:top-0 lg:flex lg:flex-col"
            >
                <div class="border-b border-border px-5 py-4">
                    <div class="flex items-center gap-3">
                        <span class="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                            <Shield class="size-4" />
                        </span>
                        <div>
                            <p class="text-sm font-semibold text-foreground">Voenix Admin</p>
                            <p class="text-xs text-muted-foreground">Operations</p>
                        </div>
                    </div>
                </div>

                <div class="flex-1 overflow-y-auto px-3 py-4">
                    <AdminNavigation :items="adminNavigationItems" />
                </div>

                <div class="border-t border-border px-5 py-4">
                    <p class="truncate text-sm text-muted-foreground">{{ userLabel }}</p>
                    <div class="mt-3 space-y-2">
                        <Button as-child variant="outline" size="sm" class="w-full justify-center">
                            <Link href="/">
                                <House class="size-4" />
                                Go to shop
                            </Link>
                        </Button>
                        <Button as-child variant="outline" size="sm" class="w-full justify-center">
                            <Link href="/logout" method="post" as="button">
                                <LogOut class="size-4" />
                                Logout
                            </Link>
                        </Button>
                    </div>
                </div>
            </aside>

            <div class="flex min-w-0 flex-1 flex-col">
                <!-- No overflow on main: the page itself scrolls, and an overflow here would turn main into
                     the scroll box of every `sticky` bar inside a view, so those bars would never stick. -->
                <main class="flex-1 px-4 py-4 sm:px-6 lg:px-8 lg:py-6">
                    <div class="mb-4 lg:hidden">
                        <Sheet v-model:open="mobileNavOpen">
                            <SheetTrigger as-child>
                                <Button variant="outline" size="sm">
                                    <Menu class="size-4" />
                                    Open navigation
                                </Button>
                            </SheetTrigger>

                            <SheetContent
                                side="left"
                                class="flex w-full max-w-xs flex-col px-4 py-4 shadow-2xl sm:max-w-xs"
                                overlay-class="z-40 bg-black/50"
                                close-label="Close admin navigation"
                            >
                                <SheetHeader class="border-b border-border pb-3 pr-10">
                                    <SheetTitle class="text-base">Navigation</SheetTitle>
                                    <SheetDescription class="sr-only"
                                        >Admin navigation links and account actions.</SheetDescription
                                    >
                                </SheetHeader>

                                <div class="flex-1 overflow-y-auto">
                                    <AdminNavigation :items="adminNavigationItems" @navigate="closeMobileNav" />
                                </div>

                                <div class="border-t border-border pt-4">
                                    <p class="truncate text-sm text-muted-foreground">{{ userLabel }}</p>
                                    <div class="mt-3 space-y-2">
                                        <SheetClose as-child>
                                            <Button as-child variant="outline" size="sm" class="w-full justify-center">
                                                <Link href="/">
                                                    <House class="size-4" />
                                                    Go to shop
                                                </Link>
                                            </Button>
                                        </SheetClose>
                                        <Button as-child variant="outline" size="sm" class="w-full justify-center">
                                            <Link href="/logout" method="post" as="button" @click="closeMobileNav">
                                                <LogOut class="size-4" />
                                                Logout
                                            </Link>
                                        </Button>
                                    </div>
                                </div>
                            </SheetContent>
                        </Sheet>
                    </div>

                    <Alert v-if="page.props.notice" variant="warning" role="status" class="mb-4 bg-background">
                        {{ page.props.notice }}
                    </Alert>

                    <Alert
                        v-if="typeof page.flash.toast === 'string'"
                        variant="info"
                        role="status"
                        class="mb-4 bg-background"
                    >
                        {{ page.flash.toast }}
                    </Alert>

                    <slot />
                </main>
            </div>
        </div>
    </div>
</template>
