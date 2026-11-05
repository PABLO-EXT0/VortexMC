// Mock Microsoft sign-in. &login=<kind> ends in that failure (offline, denied, no_license, rate_limited, ...),
// &login=early fails before a code is shown, &login=nolicence signs in an account that does not own the game.
const LOGIN = new URLSearchParams(location.search).get('login') ?? '';

export function mockLogin(accounts, publish, ok, demoTask) {
  return {
    start_microsoft_login: async (target) => {
      if (LOGIN === 'early') return { ok: false, error: { code: 'network', message: 'Could not reach Microsoft', details: {} } };
      const task_id = (await demoTask(1)).data.id;
      setTimeout(() => {
        if (LOGIN && LOGIN !== 'nolicence') {
          window.__vx_emit('login', { task_id, state: 'error', kind: LOGIN, message: 'Mock failure' });
          return;
        }
        const owner = LOGIN !== 'nolicence';
        const known = accounts.accounts.find((x) => x.id === target);
        const a = known ?? { id: `ms${Date.now()}`, type: 'microsoft', name: 'MockPlayer', uuid: '1'.repeat(32), skin_url: 'mock:skin', variant: 'classic' };
        Object.assign(a, { owner, needs_login: false });
        if (!known) { accounts.accounts.push(a); accounts.active = a.id; }
        publish();
        window.__vx_emit('login', { task_id, state: 'done', message: a.name, owner });
      }, 1500);
      return ok({ task_id, user_code: 'MOCK-CODE', verification_uri: 'https://www.microsoft.com/link', expires_in: 900 });
    },
    sign_out_account: (id) => {
      Object.assign(accounts.accounts.find((a) => a.id === id) ?? {}, { needs_login: true, owner: false });
      return publish();
    },
  };
}
