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
