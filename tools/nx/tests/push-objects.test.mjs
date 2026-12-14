// The decisions of the pre-push hook: which refs and commits a push covers, which objects it needs, where they come from, and
// what a failed publish means. Git results are inputs; nothing here runs git.
import { describe, expect, it } from 'vitest';
import { objectsNeeded, onPublishFailure, pushedRefs, rangeFor, resolveObjects } from '../push-objects.mjs';

const Z = '0'.repeat(40);
const side = (h) => JSON.stringify({ source_sha256: h });
const none = { cached: () => null, local: () => null };

describe('pushedRefs and rangeFor', () => {
  it('skips deleted refs and keeps several', () => {
    const refs = pushedRefs(`a A b B\n(delete) ${Z} refs/heads/d D\nc C d ${Z}\n`);
    expect(refs.map((r) => r.local)).toEqual(['A', 'C']);
  });
  it('uses remote..local when the remote commit is known', () => {
    expect(rangeFor({ local: 'L', remote: 'R' }, 's', () => true)).toEqual(['R..L']);
  });
  it('uses the commits not on the store remote for a new branch', () => {
    expect(rangeFor({ local: 'L', remote: Z }, 's', () => true)).toEqual(['L', '--not', '--remotes=s']);
  });
  it('uses the same fallback for a force-push over a commit that is not here', () => {
    expect(rangeFor({ local: 'L', remote: 'R' }, 's', () => false)).toEqual(['L', '--not', '--remotes=s']);
  });
});

describe('objectsNeeded', () => {
  it('names each committed sidecar text once, with its hash taken from the committed text', () => {
    const got = objectsNeeded([
      { sidecar: 'b/build/y.dko.prov.json', text: side('h2') },
      { sidecar: 'a/build/x.dko.prov.json', text: side('h1') },
      { sidecar: 'a/build/x.dko.prov.json', text: side('h1') },
    ]);
    expect(got.map((o) => [o.sidecar, o.hash, o.name, o.module])).toEqual([
      ['a/build/x.dko.prov.json', 'h1', 'x.dko.json', 'a'],
      ['b/build/y.dko.prov.json', 'h2', 'y.dko.json', 'b'],
    ]);
  });
});

describe('resolveObjects', () => {
  const objects = objectsNeeded([{ sidecar: 'mod/build/m.dko.prov.json', text: side('h1') }]);
  it('publishes the cached object, else a local build of the committed sidecar', () => {
    const cached = resolveObjects(objects, { cached: (h) => `/c/${h}`, local: () => '/l' }, null, '', 's');
    expect(cached.publish[0].file).toBe('/c/h1');
    const local = resolveObjects(objects, { cached: () => null, local: () => '/l' }, null, '', 's');
    expect(local.publish[0].file).toBe('/l');
  });
  it('needs nothing from an object the store already holds', () => {
    const r = resolveObjects(objects, none, new Set(['objects/h1/m.dko.json']), '', 's');
    expect(r).toEqual({ publish: [], errors: [] });
  });
  it('fails with a message naming the module and hash for an object built nowhere', () => {
    const r = resolveObjects(objects, none, new Set(), '', 's');
    expect(r.errors.join('\n')).toContain("object for mod at h1 isn't built; run");
  });
  it('reports why the store could not be read, and still fails for the missing object', () => {
    const r = resolveObjects(objects, none, null, 'git fetch s failed: no such remote', 's');
    const text = r.errors.join('\n');
    expect(text).toContain('could not read the objects store: git fetch s failed: no such remote');
    expect(text).toContain("isn't built");
  });
});

describe('onPublishFailure', () => {
  it('fails a push to the store remote and lets a push elsewhere go on, with a note', () => {
    expect(onPublishFailure('store', 'store', 2).code).toBe(1);
    const other = onPublishFailure('https://example.invalid/fork.git', 'store', 2);
    expect(other.code).toBe(0);
    expect(other.note).toContain('remote store');
  });
});
