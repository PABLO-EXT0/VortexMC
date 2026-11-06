// Mock Microsoft sign-in. &login=<kind> ends in that failure (offline, denied, no_license, rate_limited, ...), &login=early fails
// before a code is shown, &login=nolicence signs in an account that does not own the game, &login=hold stays on the code.
// The dev panel on Accounts (window.__vxMockDev) changes the same state while the page is open.
const search = location.search;
export const loginDev = {
  flag: search.includes('unconfigured') ? 'unconfigured' : search.includes('msa') ? 'on' : 'off',
  accounts: 'keep', outcome: new URLSearchParams(search).get('login') ?? '', gate: search.includes('msa'), memory: search.includes('tokens=memory'),
};

const SAMPLE = { type: 'microsoft', uuid: '1'.repeat(32), skin_url: 'mock:skin', variant: 'classic' };
const OFFLINE = { id: 'dev-off', type: 'offline', name: 'Marrow', uuid: '2'.repeat(32), variant: 'classic' };
const SEEDS = {
  none: () => [],
  offline: () => [OFFLINE],
  owner: () => [{ ...SAMPLE, id: 'dev-ms', name: 'Quillfeather', owner: true, needs_login: false }, OFFLINE],
  no_license: () => [{ ...SAMPLE, id: 'dev-ms', name: 'Quillfeather', owner: false, needs_login: false }, OFFLINE],
  expired: () => [{ ...SAMPLE, id: 'dev-ms', name: 'Quillfeather', owner: false, needs_login: true }, OFFLINE],
};

export function mockLogin(accounts, publish, ok, makeTask) {
  window.__vxMockDev = {
    state: loginDev,
    apply(patch) {
      Object.assign(loginDev, patch);
      if (patch.accounts && SEEDS[patch.accounts]) {
        accounts.accounts = structuredClone(SEEDS[patch.accounts]());
        accounts.active = accounts.accounts[0]?.id ?? null;
      }
      publish();
    },
  };
  return {
    start_microsoft_login: async (target) => {
      const LOGIN = loginDev.outcome;
      if (LOGIN === 'early') return { ok: false, error: { code: 'network', message: 'Could not reach Microsoft', details: {} } };
      const task = makeTask();
      const task_id = task.id;
      const end = (state) => { task.state = state; task.finished = Date.now() / 1000; window.__vx_emit('task', { ...task }); };
      const say = (progress, message) => { task.progress = progress; task.message = message; window.__vx_emit('task', { ...task }); };
      const signedIn = () => {
        if (task.state === 'cancelled') return end('cancelled');
        const owner = LOGIN !== 'nolicence';
        const known = accounts.accounts.find((x) => x.id === target);
        const a = known ?? { id: `ms${Date.now()}`, type: 'microsoft', name: 'MockPlayer', uuid: '1'.repeat(32), skin_url: 'mock:skin', variant: 'classic' };
        Object.assign(a, { owner, needs_login: false });
        if (!known) { accounts.accounts.push(a); accounts.active = a.id; }
        publish();
        end('done');
        window.__vx_emit('login', { task_id, state: 'done', message: a.name, owner });
      };
      if (LOGIN === 'hold') return ok({ task_id, user_code: 'K7QX-M2PD', verification_uri: 'https://www.microsoft.com/link', expires_in: 900 });
      setTimeout(() => {
        if (task.state === 'cancelled') return end('cancelled');
        if (LOGIN && LOGIN !== 'nolicence') {
          end('error');
          window.__vx_emit('login', { task_id, state: 'error', kind: LOGIN, message: 'Mock failure' });
          return;
        }
        say(0.4, 'Signing in to Xbox Live');
        setTimeout(() => { say(0.8, 'Reading the Minecraft profile'); setTimeout(signedIn, 250); }, 250);
      }, 1200);
      return ok({ task_id, user_code: 'MOCK-CODE', verification_uri: 'https://www.microsoft.com/link', expires_in: 900 });
    },
    sign_out_account: (id) => {
      Object.assign(accounts.accounts.find((a) => a.id === id) ?? {}, { needs_login: true, owner: false });
      return publish();
    },
  };
}
