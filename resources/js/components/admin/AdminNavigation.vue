<script setup lang="ts">
import { computed, useId } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { isRouteActive } from '@/lib/routeMatching';
import { cn } from '@/lib/utils';
import {
    getAdminNavLinkActivePatterns,
    type AdminMenuCounts,
    type AdminNavGroupItem,
    type AdminNavItem,
    type AdminNavLinkItem,
} from './adminNavigation';

interface Props {
    items: AdminNavItem[];
}

const props = defineProps<Props>();

const emit = defineEmits<{
    navigate: [];
}>();

const page = usePage<{ admin_menu_counts?: AdminMenuCounts | null }>();
const menuCounts = computed(() => page.props.admin_menu_counts ?? null);
const navigationId = useId();

const entries = computed(() => props.items);

function isLinkActive(item: AdminNavLinkItem) {
    return isRouteActive(page.url, getAdminNavLinkActivePatterns(item));
}

function isGroupActive(item: AdminNavGroupItem) {
    return item.children.some((child) => isLinkActive(child));
}

function getNavGroupHeadingId(item: AdminNavGroupItem) {
    const groupSlug = item.title.toLowerCase().replace(/[^a-z0-9]+/g, '-');

    return `admin-nav-${navigationId}-group-${groupSlug}`;
}

function handleNavigate() {
    emit('navigate');
}
</script>

<template>
    <nav class="space-y-1.5" aria-label="Admin navigation">
        <template v-for="item in entries" :key="item.type === 'link' ? item.to : item.title">
            <Link
                v-if="item.type === 'link'"
                :href="item.to"
                :aria-current="isLinkActive(item) ? 'page' : undefined"
                :class="
                    cn(
                        'group flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium transition-colors duration-200',
                        isLinkActive(item)
                            ? 'bg-primary/10 text-primary'
                            : 'text-muted-foreground hover:bg-muted hover:text-foreground',
                    )
                "
                :data-nav-title="item.title"
                data-nav-link
                @click="handleNavigate"
            >
                <span
                    v-if="item.icon"
                    :class="
                        cn(
                            'flex size-8 shrink-0 items-center justify-center rounded-md transition-colors duration-200',
                            isLinkActive(item)
                                ? 'bg-primary/12 text-primary'
                                : 'bg-background text-muted-foreground group-hover:text-foreground',
                        )
                    "
                    data-nav-icon
                >
                    <component :is="item.icon" class="size-4" />
                </span>

                <span class="truncate">{{ item.title }}</span>

                <span
                    v-if="item.badge && menuCounts"
                    class="ml-auto rounded-full bg-muted px-2 py-0.5 text-xs font-semibold text-foreground tabular-nums"
                    data-nav-badge
                >
                    {{ menuCounts[item.badge] }}
                </span>
            </Link>

            <section v-else class="space-y-1" role="group" :aria-labelledby="getNavGroupHeadingId(item)" data-nav-group>
                <div
                    :id="getNavGroupHeadingId(item)"
                    :class="
                        cn(
                            'flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-semibold transition-colors duration-200',
                            isGroupActive(item) ? 'bg-primary/5 text-primary' : 'text-muted-foreground',
                        )
                    "
                    :data-active="isGroupActive(item) ? 'true' : undefined"
                    :data-nav-title="item.title"
                    data-nav-group-heading
                >
                    <span
                        :class="
                            cn(
                                'flex size-8 shrink-0 items-center justify-center rounded-md transition-colors duration-200',
                                isGroupActive(item)
                                    ? 'bg-primary/12 text-primary'
                                    : 'bg-background text-muted-foreground',
                            )
                        "
                        data-nav-icon
                    >
                        <component :is="item.icon" class="size-4" />
                    </span>

                    <span class="truncate">{{ item.title }}</span>
                </div>

                <div class="space-y-1 pl-11" data-nav-children>
                    <Link
                        v-for="child in item.children"
                        :key="child.to"
                        :href="child.to"
                        :aria-current="isLinkActive(child) ? 'page' : undefined"
                        :class="
                            cn(
                                'block rounded-lg px-3 py-2 text-sm font-medium transition-colors duration-200',
                                isLinkActive(child)
                                    ? 'bg-primary/10 text-primary'
                                    : 'text-muted-foreground hover:bg-muted hover:text-foreground',
                            )
                        "
                        :data-nav-title="child.title"
                        data-nav-child-link
                        data-nav-link
                        @click="handleNavigate"
                    >
                        <span class="truncate">{{ child.title }}</span>
                    </Link>
                </div>
            </section>
        </template>
    </nav>
</template>
