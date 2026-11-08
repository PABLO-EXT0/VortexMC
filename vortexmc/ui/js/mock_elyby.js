// Mock Ely.by sign-in. Any name and password work except: the password "wrong" (bad credentials), a name with "2fa" (asks for the
// code 123456), "banned" (suspended), "nonet" (offline). Signing in again for an account must use that account's name.
const SKIN_NAME = 'ElyMock';

export function mockElyby(accounts, publish, ok, fail) {
  return {
    sign_in_elyby: (username, password, code, accountId) => {
      const refuse = (kind, message) => fail('auth', message, { kind });
      const name = String(username ?? '').trim();
      if (!name || typeof password !== 'string' || !password) return fail('validation', 'Enter your username and password', {});
      if (name.includes('nonet')) return fail('network', 'Could not reach Ely.by', {});
      if (password === 'wrong') return refuse('bad_credentials', 'Invalid credentials');
      if (name.includes('banned')) return refuse('banned', 'Suspended');
      if (name.includes('2fa')) {
        if (!code) return refuse('two_factor', 'Two-factor code needed');
        if (code.replace(/\s/g, '') !== '123456') return refuse('bad_totp', 'Wrong code');
      }
      const known = accounts.accounts.find((a) => a.id === accountId);
      if (known && known.name !== name && !name.includes('@')) return refuse('other_account', 'A different account');
      const a = known ?? accounts.accounts.find((x) => x.type === 'elyby' && x.name === name)
        ?? { id: `ely${Date.now()}`, type: 'elyby', name: name.includes('@') ? SKIN_NAME : name, uuid: 'e'.repeat(32), skin_url: 'ely:mock', variant: 'classic' };
      Object.assign(a, { needs_login: false });
      if (!accounts.accounts.includes(a)) accounts.accounts.push(a);
      accounts.active = a.id;
      return publish();
    },
    elyProfile: (a, skin) => ({ name: a.name, skin, variant: a.variant ?? 'classic', capes: [], stale: false, managed: 'elyby', manage_url: 'https://ely.by/skins' }),
  };
}
