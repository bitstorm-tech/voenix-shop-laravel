<script setup lang="ts">
import { computed } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Trash2 } from 'lucide-vue-next';
import ConfirmDeleteDialog from '@/components/admin/shared/ConfirmDeleteDialog.vue';
import FormField from '@/components/admin/shared/FormField.vue';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useDialogForm } from '@/composables/useDialogForm';
import {
    PRODUCTION_CHANNELS,
    type ProductionChannel,
    type ProductionDestination,
    SPOD_ENVIRONMENTS,
    type SpodEnvironment,
} from '@/types/productionDestination';
import type { Supplier } from '@/types/supplier';

const props = defineProps<{
    destination: ProductionDestination | null;
    suppliers: Supplier[];
}>();

const open = defineModel<boolean>('open', { required: true });

const DEFAULT_SFTP_PORT = '22';
const DEFAULT_REMOTE_PATH = '/';
const DEFAULT_TIMEOUT_SECONDS = '30';

const CHANNEL_LABELS: Record<ProductionChannel, string> = {
    SFTP: 'SFTP upload',
    SPOD: 'SPOD (print-on-demand API)',
};

const ENVIRONMENT_LABELS: Record<SpodEnvironment, string> = {
    STAGING: 'Staging',
    PRODUCTION: 'Production',
};

// The inputs hold their text as typed; `payload` converts it to what the server takes.
const emptyForm = {
    supplier_id: '',
    channel: 'SFTP' as ProductionChannel,
    label: '',
    enabled: true,
    notification_email: '',
    notification_name: '',
    host: '',
    port: DEFAULT_SFTP_PORT,
    username: '',
    host_key_fingerprint: '',
    remote_path: DEFAULT_REMOTE_PATH,
    environment: 'STAGING' as SpodEnvironment,
    /** Write-only: never filled from a response, a stored secret is not readable. */
    secret: '',
    timeout_seconds: DEFAULT_TIMEOUT_SECONDS,
};
type DestinationForm = typeof emptyForm;

const form = useForm({ ...emptyForm });
const deletion = useForm<{ destination?: string }>({});

const isEditMode = computed(() => props.destination !== null);
const busy = computed(() => form.processing || deletion.processing);
const url = computed(() =>
    props.destination ? `/admin/production-destinations/${props.destination.id}` : '/admin/production-destinations',
);
const dialogTitle = computed(() => (isEditMode.value ? 'Edit Production Destination' : 'New Production Destination'));

/**
 * A stored secret can be kept, but only on an existing destination: a create has nothing to keep,
 * so the field is required there and the hint says which of the two situations the user is in.
 */
const secretHint = computed(() =>
    isEditMode.value
        ? 'Leave empty to keep the stored value.'
        : 'Required. It is stored write-only and never shown again.',
);

const supplierSelectValue = computed({
    get: () => form.supplier_id,
    set: (value: string) => {
        form.supplier_id = value;
        form.clearErrors('supplier_id');
    },
});

const channelSelectValue = computed({
    get: () => form.channel,
    set: (value: string) => {
        form.channel = value as ProductionChannel;
        form.clearErrors();
    },
});

const environmentSelectValue = computed({
    get: () => form.environment,
    set: (value: string) => {
        form.environment = value as SpodEnvironment;
        form.clearErrors('environment');
    },
});

const { isDeleteDialogOpen } = useDialogForm({
    open,
    resetKeys: () => [props.destination?.id],
    resetForm() {
        const destination = props.destination;

        form.defaults({
            supplier_id: destination?.supplier_id.toString() ?? '',
            channel: destination?.channel ?? 'SFTP',
            label: destination?.label ?? '',
            enabled: destination?.enabled ?? true,
            notification_email: destination?.notification_email ?? '',
            notification_name: destination?.notification_name ?? '',
            host: destination?.host ?? '',
            port: destination?.port?.toString() ?? DEFAULT_SFTP_PORT,
            username: destination?.username ?? '',
            host_key_fingerprint: destination?.host_key_fingerprint ?? '',
            remote_path: destination?.remote_path ?? DEFAULT_REMOTE_PATH,
            environment: destination?.environment ?? 'STAGING',
            secret: '',
            timeout_seconds: destination?.timeout_seconds.toString() ?? DEFAULT_TIMEOUT_SECONDS,
        });
        form.reset();
        form.clearErrors();
        deletion.clearErrors();
    },
});

function errorFor(field: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[field];
}

function toNumber(value: string): number | null {
    return value.trim() === '' ? null : Number(value);
}

/** Only the fields of the chosen channel are sent; the server refuses the other channel's. */
function payload(data: DestinationForm) {
    const sftp = data.channel === 'SFTP';
    const values = {
        supplier_id: toNumber(data.supplier_id),
        channel: data.channel,
        label: data.label,
        enabled: data.enabled,
        // Only the SFTP delivery mails the producer; a hidden field must not send a stale value.
        notification_email: sftp ? data.notification_email : null,
        notification_name: sftp ? data.notification_name : null,
        host: sftp ? data.host : null,
        port: sftp ? toNumber(data.port.trim() || DEFAULT_SFTP_PORT) : null,
        username: sftp ? data.username : null,
        host_key_fingerprint: sftp ? data.host_key_fingerprint : null,
        remote_path: sftp ? data.remote_path.trim() || DEFAULT_REMOTE_PATH : null,
        environment: sftp ? null : data.environment,
        timeout_seconds: toNumber(data.timeout_seconds),
    };

    // An omitted secret is what tells the server to keep the stored one.
    return data.secret.trim() === '' ? values : { ...values, secret: data.secret };
}

function saveDestination() {
    form.transform(payload).submit(isEditMode.value ? 'put' : 'post', url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
    });
}

function deleteDestination() {
    deletion.delete(url.value, {
        preserveScroll: true,
        onSuccess: () => (open.value = false),
        onError: () => (isDeleteDialogOpen.value = false),
    });
}
</script>

<template>
    <Dialog v-model:open="open">
        <DialogContent
            class="max-h-[calc(100dvh-2rem)] w-[calc(100%-2rem)] max-w-3xl overflow-y-auto rounded-xl"
            @interact-outside.prevent
        >
            <DialogHeader>
                <DialogTitle>{{ dialogTitle }}</DialogTitle>
            </DialogHeader>

            <form class="space-y-6" @submit.prevent="saveDestination">
                <Alert v-if="deletion.errors.destination" variant="destructive">
                    {{ deletion.errors.destination }}
                </Alert>

                <div class="grid gap-4 md:grid-cols-2">
                    <FormField
                        label="Supplier"
                        for="destination-supplier"
                        :error="errorFor('supplier_id')"
                        :hint="isEditMode ? 'The supplier is fixed once a destination exists.' : undefined"
                    >
                        <Select v-model="supplierSelectValue" :disabled="isEditMode">
                            <SelectTrigger id="destination-supplier" data-testid="destination-supplier">
                                <SelectValue placeholder="Select supplier" />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem
                                    v-for="supplier in suppliers"
                                    :key="supplier.id"
                                    :value="supplier.id.toString()"
                                >
                                    {{ supplier.name }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                    </FormField>

                    <FormField
                        label="Channel"
                        for="destination-channel"
                        :error="errorFor('channel')"
                        :hint="
                            isEditMode
                                ? 'The channel is fixed once a destination exists. Create a new destination to use another channel.'
                                : 'The channel decides which account this destination needs.'
                        "
                    >
                        <Select v-model="channelSelectValue" :disabled="isEditMode">
                            <SelectTrigger id="destination-channel" data-testid="destination-channel">
                                <SelectValue placeholder="Select channel" />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectItem v-for="channel in PRODUCTION_CHANNELS" :key="channel" :value="channel">
                                    {{ CHANNEL_LABELS[channel] }}
                                </SelectItem>
                            </SelectContent>
                        </Select>
                    </FormField>

                    <FormField label="Label" for="destination-label" :error="errorFor('label')">
                        <Input
                            id="destination-label"
                            v-model="form.label"
                            type="text"
                            maxlength="255"
                            placeholder="e.g. Acme production upload"
                            data-testid="destination-label"
                            :aria-invalid="errorFor('label') ? true : undefined"
                        />
                    </FormField>

                    <div class="flex items-center gap-3 md:pt-7">
                        <Checkbox id="destination-enabled" v-model="form.enabled" />
                        <Label for="destination-enabled">Enabled</Label>
                    </div>
                </div>

                <fieldset
                    v-if="form.channel === 'SFTP'"
                    class="space-y-4 border-t border-border pt-5"
                    data-testid="destination-notification-form"
                >
                    <legend class="text-base font-semibold text-foreground">Notification</legend>
                    <div class="grid gap-4 md:grid-cols-2">
                        <FormField
                            label="Notification email"
                            for="destination-notification-email"
                            :error="errorFor('notification_email')"
                            hint="Optional. Gets an info mail after each PDF upload to the SFTP server."
                        >
                            <Input
                                id="destination-notification-email"
                                v-model="form.notification_email"
                                type="email"
                                maxlength="255"
                                data-testid="destination-notification-email"
                                :aria-invalid="errorFor('notification_email') ? true : undefined"
                            />
                        </FormField>
                        <FormField
                            label="Notification name"
                            for="destination-notification-name"
                            :error="errorFor('notification_name')"
                        >
                            <Input
                                id="destination-notification-name"
                                v-model="form.notification_name"
                                type="text"
                                maxlength="255"
                            />
                        </FormField>
                    </div>
                </fieldset>

                <fieldset
                    v-if="form.channel === 'SFTP'"
                    class="space-y-4 border-t border-border pt-5"
                    data-testid="destination-sftp-form"
                >
                    <legend class="text-base font-semibold text-foreground">SFTP account</legend>
                    <div class="grid gap-4 md:grid-cols-2">
                        <FormField label="Host" for="destination-sftp-host" :error="errorFor('host')">
                            <Input
                                id="destination-sftp-host"
                                v-model="form.host"
                                type="text"
                                maxlength="255"
                                data-testid="destination-sftp-host"
                                :aria-invalid="errorFor('host') ? true : undefined"
                            />
                        </FormField>
                        <FormField label="Port" for="destination-sftp-port" :error="errorFor('port')">
                            <Input
                                id="destination-sftp-port"
                                v-model="form.port"
                                type="number"
                                inputmode="numeric"
                                min="1"
                                max="65535"
                                step="1"
                                :aria-invalid="errorFor('port') ? true : undefined"
                            />
                        </FormField>
                        <FormField label="Username" for="destination-sftp-username" :error="errorFor('username')">
                            <Input
                                id="destination-sftp-username"
                                v-model="form.username"
                                type="text"
                                maxlength="255"
                                autocomplete="off"
                                :aria-invalid="errorFor('username') ? true : undefined"
                            />
                        </FormField>
                        <FormField
                            label="Password"
                            for="destination-sftp-password"
                            :error="errorFor('secret')"
                            :hint="secretHint"
                        >
                            <PasswordInput
                                id="destination-sftp-password"
                                v-model="form.secret"
                                maxlength="512"
                                autocomplete="new-password"
                                data-testid="destination-sftp-password"
                                :aria-invalid="errorFor('secret') ? true : undefined"
                            />
                        </FormField>
                        <FormField
                            label="Host key fingerprint"
                            for="destination-sftp-fingerprint"
                            :error="errorFor('host_key_fingerprint')"
                        >
                            <Input
                                id="destination-sftp-fingerprint"
                                v-model="form.host_key_fingerprint"
                                type="text"
                                maxlength="255"
                                :aria-invalid="errorFor('host_key_fingerprint') ? true : undefined"
                            />
                        </FormField>
                        <FormField
                            label="Remote path"
                            for="destination-sftp-remote-path"
                            :error="errorFor('remote_path')"
                        >
                            <Input
                                id="destination-sftp-remote-path"
                                v-model="form.remote_path"
                                type="text"
                                maxlength="1024"
                                :aria-invalid="errorFor('remote_path') ? true : undefined"
                            />
                        </FormField>
                        <FormField
                            label="Timeout (seconds)"
                            for="destination-sftp-timeout"
                            :error="errorFor('timeout_seconds')"
                        >
                            <Input
                                id="destination-sftp-timeout"
                                v-model="form.timeout_seconds"
                                type="number"
                                inputmode="numeric"
                                min="1"
                                max="3600"
                                step="1"
                                :aria-invalid="errorFor('timeout_seconds') ? true : undefined"
                            />
                        </FormField>
                    </div>
                </fieldset>

                <fieldset v-else class="space-y-4 border-t border-border pt-5" data-testid="destination-spod-form">
                    <legend class="text-base font-semibold text-foreground">SPOD account</legend>
                    <div class="grid gap-4 md:grid-cols-2">
                        <FormField
                            label="Environment"
                            for="destination-spod-environment"
                            :error="errorFor('environment')"
                        >
                            <Select v-model="environmentSelectValue">
                                <SelectTrigger
                                    id="destination-spod-environment"
                                    data-testid="destination-spod-environment"
                                >
                                    <SelectValue placeholder="Select environment" />
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectItem
                                        v-for="environment in SPOD_ENVIRONMENTS"
                                        :key="environment"
                                        :value="environment"
                                    >
                                        {{ ENVIRONMENT_LABELS[environment] }}
                                    </SelectItem>
                                </SelectContent>
                            </Select>
                        </FormField>
                        <FormField
                            label="Timeout (seconds)"
                            for="destination-spod-timeout"
                            :error="errorFor('timeout_seconds')"
                        >
                            <Input
                                id="destination-spod-timeout"
                                v-model="form.timeout_seconds"
                                type="number"
                                inputmode="numeric"
                                min="1"
                                max="3600"
                                step="1"
                                data-testid="destination-spod-timeout"
                                :aria-invalid="errorFor('timeout_seconds') ? true : undefined"
                            />
                        </FormField>
                        <FormField
                            label="Access token"
                            for="destination-spod-access-token"
                            class="md:col-span-2"
                            :error="errorFor('secret')"
                            :hint="secretHint"
                        >
                            <PasswordInput
                                id="destination-spod-access-token"
                                v-model="form.secret"
                                maxlength="512"
                                autocomplete="off"
                                label="Show access token"
                                data-testid="destination-spod-access-token"
                                :aria-invalid="errorFor('secret') ? true : undefined"
                            />
                        </FormField>
                    </div>
                </fieldset>

                <DialogFooter class="gap-2 border-t border-border pt-5">
                    <template v-if="destination">
                        <Button
                            type="button"
                            variant="destructive"
                            class="sm:mr-auto"
                            :disabled="busy"
                            @click="isDeleteDialogOpen = true"
                        >
                            <Trash2 class="size-4" />
                            Delete Destination
                        </Button>
                        <ConfirmDeleteDialog
                            v-model:open="isDeleteDialogOpen"
                            title="Delete production destination?"
                            :description="`This permanently deletes ${destination.label} including its stored credentials. A destination that jobs still reference cannot be deleted — disable it instead.`"
                            confirm-label="Delete Destination"
                            :deleting="deletion.processing"
                            confirm-test-id="confirm-delete-destination"
                            @confirm="deleteDestination"
                        />
                    </template>

                    <Button type="button" variant="outline" :disabled="busy" @click="open = false">Cancel</Button>
                    <Button type="submit" :disabled="busy">
                        {{ form.processing ? 'Saving...' : 'Save Destination' }}
                    </Button>
                </DialogFooter>
            </form>
        </DialogContent>
    </Dialog>
</template>
