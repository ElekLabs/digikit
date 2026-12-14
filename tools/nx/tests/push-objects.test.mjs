// The decision of the pre-push hook: which objects a push needs, from the files its commits changed.
import { describe, expect, it } from 'vitest';
import { objectsForPush, pushRanges } from '../push-objects.mjs';

const hashOf = (f) => `h:${f}`;

describe('objectsForPush', () => {
  it('names the object of each changed sidecar once, in order', () => {
    const files = [
      'runtime/core/build/runtime.dko.prov.json',
      'docs/x.md',
      'runtime/core/build/runtime.dko.prov.json',
      'services/fx/dks/build/fx.dko.prov.json',
    ];
    expect(objectsForPush(files, hashOf, () => true)).toEqual([
      {
        sidecar: 'runtime/core/build/runtime.dko.prov.json',
        object: 'runtime/core/build/runtime.dko.json',
        hash: 'h:runtime/core/build/runtime.dko.prov.json',
      },
      {
        sidecar: 'services/fx/dks/build/fx.dko.prov.json',
        object: 'services/fx/dks/build/fx.dko.json',
        hash: 'h:services/fx/dks/build/fx.dko.prov.json',
      },
    ]);
  });
  it('needs nothing when no sidecar changed or the sidecar was deleted', () => {
    expect(objectsForPush(['a.ts', 'b/build/x.dko.json'], hashOf, () => true)).toEqual([]);
    expect(objectsForPush(['runtime/core/build/runtime.dko.prov.json'], hashOf, () => false)).toEqual([]);
  });
});

describe('pushRanges', () => {
  it('uses remote..local for an existing ref, the unpushed commits for a new one, and skips a deletion', () => {
    const z = '0'.repeat(40);
    const out = pushRanges(
      `refs/heads/a aaa refs/heads/a bbb\nrefs/heads/n ccc refs/heads/n ${z}\n(delete) ${z} refs/heads/d ddd\n`,
    );
    expect(out).toEqual([['bbb..aaa'], ['ccc', '--not', '--remotes']]);
  });
});
