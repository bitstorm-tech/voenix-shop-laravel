import type { Component } from 'vue';
import { Bot, CircleAlert, Coins, Database, FileText, ImageOff, KeyRound, ShoppingCart } from 'lucide-vue-next';

export interface AdminNavLinkItem {
    type: 'link';
    title: string;
    to: string;
    icon?: Component;
    activePatterns?: string[];
    /** Which count of the shared `admin_menu_counts` prop the link shows as a badge. */
    badge?: keyof AdminMenuCounts;
}

export interface AdminMenuCounts {
    /** Paid orders not fully shipped. */
    unshipped_orders: number;
    open_findings: number;
    pending_magic_coin_requests: number;
}

export interface AdminNavGroupItem {
    type: 'group';
    title: string;
    icon: Component;
    children: AdminNavLinkItem[];
}

export type AdminNavItem = AdminNavLinkItem | AdminNavGroupItem;

// Only pages already ported to Laravel; copy the remaining entries from the Kotlin app as their pages move.
export const adminNavigationItems: AdminNavItem[] = [
    {
        type: 'group',
        title: 'Prompts',
        icon: Bot,
        children: [
            {
                type: 'link',
                title: 'All Prompts',
                to: '/admin/prompts',
                activePatterns: ['/admin/prompts', '/admin/prompts/create', '/admin/prompts/:id/edit'],
            },
            {
                type: 'link',
                title: 'Categories',
                to: '/admin/prompt-categories',
            },
            {
                type: 'link',
                title: 'Slots',
                to: '/admin/prompt-slots',
            },
        ],
    },
    {
        type: 'group',
        title: 'Articles',
        icon: FileText,
        children: [
            {
                type: 'link',
                title: 'Mugs',
                to: '/admin/mugs',
                activePatterns: ['/admin/mugs', '/admin/mugs/create', '/admin/mugs/:id/edit'],
            },
            {
                type: 'link',
                title: 'SPOD Articles',
                to: '/admin/spod-articles',
                // A sync run creates SPOD articles, so there is no create page.
                activePatterns: ['/admin/spod-articles', '/admin/spod-articles/:id/edit'],
            },
            {
                type: 'link',
                title: 'Categories',
                to: '/admin/article-categories',
            },
        ],
    },
    {
        type: 'group',
        title: 'Masterdata',
        icon: Database,
        children: [
            {
                type: 'link',
                title: 'Suppliers',
                to: '/admin/suppliers',
            },
            {
                type: 'link',
                title: 'Logistics',
                to: '/admin/production-jobs',
            },
            {
                type: 'link',
                title: 'Production Destinations',
                to: '/admin/production-destinations',
            },
            {
                type: 'link',
                title: 'SPOD Simulation',
                to: '/admin/spod-simulations',
            },
            {
                type: 'link',
                title: 'Countries',
                to: '/admin/countries',
            },
            {
                type: 'link',
                title: 'VAT',
                to: '/admin/vat',
            },
            {
                type: 'link',
                title: 'Promotions',
                to: '/admin/promotions',
            },
        ],
    },
    {
        type: 'link',
        title: 'Orders',
        to: '/admin/orders',
        icon: ShoppingCart,
        activePatterns: ['/admin/orders', '/admin/orders/:id'],
        badge: 'unshipped_orders',
    },
    {
        type: 'link',
        title: 'Operations',
        to: '/admin/operations',
        icon: CircleAlert,
        badge: 'open_findings',
    },
    {
        type: 'link',
        title: 'Magic Coins',
        to: '/admin/magic-coin-requests',
        icon: Coins,
        badge: 'pending_magic_coin_requests',
    },
    {
        type: 'link',
        title: 'Orphaned images',
        to: '/admin/orphan-images',
        icon: ImageOff,
    },
    {
        type: 'link',
        title: 'Access tokens',
        to: '/admin/access-tokens',
        icon: KeyRound,
    },
];

export function getAdminNavLinkActivePatterns(item: AdminNavLinkItem): string[] {
    return item.activePatterns ?? [item.to];
}
