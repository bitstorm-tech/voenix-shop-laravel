import { createI18n } from 'vue-i18n';
import de from './locales/de.json';
import en from './locales/en.json';

const STORAGE_KEY = 'voenix-locale';

function getStoredLocale(): string {
    if (typeof window === 'undefined') return 'de';
    try {
        return localStorage.getItem(STORAGE_KEY) || 'de';
    } catch {
        return 'de';
    }
}

const i18n = createI18n({
    legacy: false,
    locale: getStoredLocale(),
    fallbackLocale: 'de',
    messages: {
        de,
        en,
    },
});

/** The server sends account errors as translation keys; any other message is shown as it is. */
export function translateMessage(message: string | undefined): string | undefined {
    return message !== undefined && i18n.global.te(message) ? i18n.global.t(message) : message;
}

export default i18n;
