<script setup lang="ts">
import { Link, usePage } from '@inertiajs/vue3';
import VoenixLogo from '@/../images/voenix-logo-text.svg';
import type { SharedProps } from '@/types/shop';
import { LogIn } from 'lucide-vue-next';
import {
    NavigationMenu,
    NavigationMenuContent,
    NavigationMenuIndicator,
    NavigationMenuItem,
    NavigationMenuList,
    NavigationMenuTrigger,
    NavigationMenuViewport,
} from '@/components/ui/navigation-menu';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import CartButton from './CartButton.vue';
import HeaderCategoryMenuPanel from './HeaderCategoryMenuPanel.vue';
import LanguageDropdown from './LanguageDropdown.vue';
import MobileMenu from './MobileMenu.vue';
import ThemeToggle from './ThemeToggle.vue';
import UserMenu from './UserMenu.vue';

const { t } = useI18n();
const page = usePage<SharedProps>();
const MEGA_MENU_DELAY_MS = 10;

const menuCategories = computed(() => page.props.navigation);
const isAuthenticated = computed(() => page.props.auth.user !== null);

function isCategoryActive(categoryId: number) {
    const url = new URL(page.url, 'http://localhost');

    return url.pathname === '/products' && url.searchParams.get('category') === categoryId.toString();
}
</script>

<template>
    <header class="border-b border-border bg-background-soft">
        <NavigationMenu
            :delay-duration="MEGA_MENU_DELAY_MS"
            class="relative z-40 block max-w-none flex-none items-stretch justify-start"
        >
            <div class="flex h-14 items-stretch px-4 md:h-16 md:px-8">
                <Link class="inline-flex h-full shrink-0 items-center" href="/">
                    <img alt="Voenix.Shop" class="block h-9 w-auto md:h-10" :src="VoenixLogo" />
                </Link>

                <div class="hidden h-full min-w-0 flex-1 justify-center overflow-visible md:flex">
                    <NavigationMenuList v-if="menuCategories.length > 0" class="flex h-full list-none">
                        <NavigationMenuItem v-for="category in menuCategories" :key="category.id" class="flex h-full">
                            <NavigationMenuTrigger
                                variant="plain"
                                class="h-full gap-2 px-4 select-none"
                                :class="{ 'text-primary': isCategoryActive(category.id) }"
                            >
                                {{ category.name }}
                            </NavigationMenuTrigger>
                            <NavigationMenuContent
                                class="data-[state=closed]:hidden data-[state=open]:animate-in data-[state=open]:fade-in-0"
                            >
                                <HeaderCategoryMenuPanel :category="category" />
                            </NavigationMenuContent>
                        </NavigationMenuItem>
                    </NavigationMenuList>

                    <Link
                        v-else
                        href="/products"
                        class="inline-flex h-full items-center px-4 text-sm font-medium text-foreground transition-colors hover:text-muted-foreground"
                    >
                        {{ t('header.products') }}
                    </Link>
                </div>

                <div class="flex-1 md:hidden"></div>

                <div class="hidden shrink-0 items-center gap-4 md:flex">
                    <template v-if="!isAuthenticated">
                        <Link
                            href="/login"
                            class="inline-flex items-center gap-2 text-sm font-medium text-foreground hover:text-muted-foreground transition-colors"
                        >
                            <LogIn class="size-4" />
                            {{ t('header.login') }}
                        </Link>
                    </template>

                    <UserMenu v-if="isAuthenticated" />
                    <ThemeToggle />
                    <LanguageDropdown />
                    <CartButton />
                </div>

                <div class="flex shrink-0 items-center gap-2 md:hidden">
                    <CartButton />
                    <MobileMenu />
                </div>
            </div>

            <NavigationMenuIndicator />

            <NavigationMenuViewport
                class="mt-0 w-screen rounded-none border-x-0 border-t-0 border-b border-border bg-background-soft text-foreground shadow-[0_24px_55px_oklch(0_0_0_/_0.13)] data-[state=open]:animate-in data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[state=open]:fade-in-0 md:w-screen"
            />
        </NavigationMenu>
    </header>
</template>
