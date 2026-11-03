import { store } from '../store.js';
import { emptyState, noticeCard } from '../components/states.js';

export default async function mount(host) {
  const { configured } = store.get().info;
  host.append(emptyState({
    title: 'No accounts',
    body: 'Offline profiles arrive in M2; Microsoft sign-in, multiple accounts and skins in M4.',
  }));
  if (!configured.microsoft_client_id) {
    host.append(noticeCard({
      title: 'Microsoft sign-in is not configured',
      body: 'Set VORTEX_MS_CLIENT_ID (environment, .env, or config.local.json) with your Azure app client ID. Needed from M4.',
    }));
  }
}
