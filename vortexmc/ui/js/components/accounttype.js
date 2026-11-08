// The name of an account's kind, as shown on badges, in the account menu and on Home.
import { t } from '../i18n.js';

export const accountTypeName = (a) => (a.type === 'microsoft' ? t('accounts.microsoft') : a.type === 'elyby' ? t('accounts.elyby') : t('common.offline'));
