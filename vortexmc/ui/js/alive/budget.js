// Particle budget: every particle system in the app (the ambient canvas, the Home hero) asks here before it spawns.
// Owners with a higher priority are served first; when one claims more, lower ones are told their new share and
// shrink. Pure, so node can test it.
export const PARTICLE_BUDGET = 80;

export function createBudget(total = PARTICLE_BUDGET) {
  const owners = new Map();   // owner -> { want, priority, onChange, got, order }
  let order = 0;

  function share() {
    let left = total;
    const sorted = [...owners.entries()].sort((a, b) => b[1].priority - a[1].priority || a[1].order - b[1].order);
    const changed = [];
    for (const [owner, o] of sorted) {
      const got = Math.max(0, Math.min(o.want, left));
      left -= got;
      if (got !== o.got) { o.got = got; changed.push([owner, o]); }
    }
    return changed;
  }

  return {
    total,
    // Returns how many particles `owner` may draw. onChange(n) hears later changes to that number.
    claim(owner, want, { priority = 0, onChange = null } = {}) {
      const prev = owners.get(owner);
      owners.set(owner, { want: Math.max(0, Math.round(want)), priority, onChange, got: prev?.got ?? -1, order: prev?.order ?? order++ });
      for (const [o, rec] of share()) if (o !== owner) rec.onChange?.(rec.got);
      return owners.get(owner).got;
    },
    release(owner) {
      if (!owners.delete(owner)) return;
      for (const [, rec] of share()) rec.onChange?.(rec.got);
    },
    get used() { let n = 0; for (const o of owners.values()) n += Math.max(0, o.got); return n; },
    granted: (owner) => Math.max(0, owners.get(owner)?.got ?? 0),
  };
}

export const budget = createBudget();
