import type { Supplier } from '@/types/supplier';

export const PRODUCTION_CHANNELS = ['SFTP', 'SPOD'] as const;
export type ProductionChannel = (typeof PRODUCTION_CHANNELS)[number];

export const SPOD_ENVIRONMENTS = ['STAGING', 'PRODUCTION'] as const;
export type SpodEnvironment = (typeof SPOD_ENVIRONMENTS)[number];

/**
 * The SFTP fields are set only on SFTP destinations, `environment` only on SPOD ones. The secret
 * (SFTP password or SPOD access token) is write-only and never part of a response.
 */
export interface ProductionDestination {
    id: number;
    supplier_id: number;
    channel: ProductionChannel;
    label: string;
    enabled: boolean;
    notification_email: string | null;
    notification_name: string | null;
    host: string | null;
    port: number | null;
    username: string | null;
    host_key_fingerprint: string | null;
    remote_path: string | null;
    environment: SpodEnvironment | null;
    timeout_seconds: number;
    supplier: Supplier;
}

export interface SpodSyncLine {
    article_id: number | null;
    spreadconnect_article_id: string;
    name: string;
    hotspot: string | null;
}

export interface SpodSyncWarning {
    code: string;
    spreadconnect_article_id: string | null;
    detail: string;
}

export interface SpodSyncLists {
    created: SpodSyncLine[];
    updated: SpodSyncLine[];
    unchanged: SpodSyncLine[];
    deactivated: SpodSyncLine[];
    failed: SpodSyncLine[];
    warnings: SpodSyncWarning[];
}

export interface SpodSyncProgress extends SpodSyncLists {
    /** The installation the run reads; `null` in a state saved before it was recorded. */
    environment: SpodEnvironment | null;
    phase: 'LISTING' | 'ARTICLES' | 'SWEEPING';
    started_at: string;
    fetched_articles: number;
    processed_articles: number;
    current_article: string | null;
}

export interface SpodSyncReport extends SpodSyncLists {
    /** `STOPPED`: the run broke or its worker died; the lists hold what it did until then. */
    status: 'COMPLETED' | 'FAILED' | 'STOPPED';
    environment: SpodEnvironment | null;
    failure: string | null;
    started_at: string;
    finished_at: string;
    fetched_articles: number;
}

/** A running sync's progress, or the last finished one's report; both `null` before the first run. */
export interface SpodSyncState {
    progress: SpodSyncProgress | null;
    report: SpodSyncReport | null;
}
