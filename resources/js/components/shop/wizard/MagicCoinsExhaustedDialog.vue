<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { CheckCircle2, Coins, Loader2, LogIn, Sparkles, UserPlus } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
import { Alert } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import type { CustomerMagicCoinRequestStatus } from '@/lib/magicCoins';
import { withRedirect } from '@/lib/redirect';
import { xsrfToken } from '@/lib/xsrf';
import type { SharedProps } from '@/types/shop';

const props = defineProps<{
    open: boolean;
}>();

const emit = defineEmits<{
    'update:open': [value: boolean];
    'coins-available': [];
}>();

const { t } = useI18n();
const page = usePage<SharedProps>();
const isAuthenticated = computed(() => page.props.auth.user !== null);

const requestState = shallowRef<CustomerMagicCoinRequestStatus | null>(null);
const isLoadingStatus = shallowRef(false);
const isSubmitting = shallowRef(false);
const errorMessage = shallowRef<string | null>(null);

function sendRequest(method: 'GET' | 'POST'): Promise<Response> {
    return fetch('/magic-coin-request', {
        method,
        cache: 'no-store',
        headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
    });
}

async function statusOf(response: Response): Promise<CustomerMagicCoinRequestStatus> {
    return ((await response.json()) as { status: CustomerMagicCoinRequestStatus }).status;
}

async function loadStatus() {
    if (!isAuthenticated.value) {
        requestState.value = null;
        errorMessage.value = null;
        return;
    }

    isLoadingStatus.value = true;
    errorMessage.value = null;
    try {
        const response = await sendRequest('GET');
        if (!response.ok) throw new Error(response.statusText);
        requestState.value = await statusOf(response);
    } catch {
        requestState.value = 'CAN_REQUEST';
        errorMessage.value = t('magicCoins.dialog.loadError');
    } finally {
        isLoadingStatus.value = false;
    }
}

async function submitRequest() {
    isSubmitting.value = true;
    errorMessage.value = null;
    try {
        const response = await sendRequest('POST');
        if (response.status === 429) {
            errorMessage.value = t('magicCoins.dialog.rateLimited');
            return;
        }
        // A refused request (blocked, already pending, coins left) answers the state to show instead.
        if (![201, 403, 409].includes(response.status)) throw new Error(response.statusText);
        requestState.value = await statusOf(response);
        if (requestState.value === 'COINS_AVAILABLE') emit('coins-available');
    } catch {
        errorMessage.value = t('magicCoins.dialog.submitError');
    } finally {
        isSubmitting.value = false;
    }
}

function close() {
    emit('update:open', false);
}

watch(
    () => [props.open, isAuthenticated.value] as const,
    ([open]) => {
        if (open) {
            void loadStatus();
        } else {
            errorMessage.value = null;
        }
    },
    { immediate: true },
);
</script>

<template>
    <Dialog :open="open" @update:open="emit('update:open', $event)">
        <DialogContent class="sm:max-w-md" data-testid="magic-coins-dialog">
            <DialogHeader class="text-left">
                <div class="mb-3 flex size-11 items-center justify-center rounded-full bg-primary/10 text-primary">
                    <CheckCircle2 v-if="requestState === 'PENDING'" class="size-5" aria-hidden="true" />
                    <Sparkles v-else-if="requestState === 'COINS_AVAILABLE'" class="size-5" aria-hidden="true" />
                    <Coins v-else class="size-5" aria-hidden="true" />
                </div>
                <DialogTitle>
                    {{
                        requestState === 'PENDING'
                            ? t('magicCoins.dialog.pendingTitle')
                            : requestState === 'COINS_AVAILABLE'
                              ? t('magicCoins.dialog.availableTitle')
                              : t('magicCoins.dialog.title')
                    }}
                </DialogTitle>
                <DialogDescription>
                    <template v-if="!isAuthenticated">
                        {{ t('magicCoins.dialog.guestDescription') }}
                    </template>
                    <template v-else-if="isLoadingStatus">
                        {{ t('magicCoins.dialog.loading') }}
                    </template>
                    <template v-else-if="requestState === 'PENDING'">
                        {{ t('magicCoins.dialog.pendingDescription') }}
                    </template>
                    <template v-else-if="requestState === 'BLOCKED'">
                        {{ t('magicCoins.dialog.blockedDescription') }}
                    </template>
                    <template v-else-if="requestState === 'COINS_AVAILABLE'">
                        {{ t('magicCoins.dialog.availableDescription') }}
                    </template>
                    <template v-else>
                        {{ t('magicCoins.dialog.requestDescription') }}
                    </template>
                </DialogDescription>
            </DialogHeader>

            <div v-if="isLoadingStatus" class="flex justify-center py-4">
                <Loader2 class="size-6 animate-spin text-primary" aria-hidden="true" />
            </div>

            <Alert v-if="errorMessage" variant="destructive" data-testid="magic-coins-dialog-error">
                {{ errorMessage }}
            </Alert>

            <DialogFooter class="flex-col gap-2 sm:flex-row sm:justify-end">
                <template v-if="!isAuthenticated">
                    <Button as-child variant="outline">
                        <Link :href="withRedirect('/register', page.url)" @click="close">
                            <UserPlus class="size-4" />
                            {{ t('magicCoins.dialog.registerButton') }}
                        </Link>
                    </Button>
                    <Button as-child>
                        <Link :href="withRedirect('/login', page.url)" @click="close">
                            <LogIn class="size-4" />
                            {{ t('magicCoins.dialog.loginButton') }}
                        </Link>
                    </Button>
                </template>

                <template v-else-if="isLoadingStatus">
                    <Button type="button" variant="outline" @click="close">
                        {{ t('magicCoins.dialog.closeButton') }}
                    </Button>
                </template>

                <template v-else-if="requestState === 'CAN_REQUEST'">
                    <Button type="button" variant="outline" :disabled="isSubmitting" @click="close">
                        {{ t('magicCoins.dialog.closeButton') }}
                    </Button>
                    <Button
                        type="button"
                        :disabled="isSubmitting"
                        data-testid="request-magic-coins-button"
                        @click="submitRequest"
                    >
                        <Loader2 v-if="isSubmitting" class="size-4 animate-spin" />
                        <Coins v-else class="size-4" />
                        {{ t('magicCoins.dialog.requestButton') }}
                    </Button>
                </template>

                <template v-else>
                    <Button type="button" @click="close">
                        {{ t('magicCoins.dialog.closeButton') }}
                    </Button>
                </template>
            </DialogFooter>
        </DialogContent>
    </Dialog>
</template>
