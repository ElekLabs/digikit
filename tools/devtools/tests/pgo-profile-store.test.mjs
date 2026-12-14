import { describe, expect, it } from 'vitest';
import { ProfileStore, isOnMain, pickNewest } from '../pgo/profile-store.mjs';

const by = (name, trainedAt, fileTime = 0) => ({ record: { name }, trainedAt, fileTime });

describe('pickNewest', () => {
  it('takes the by-key record with the latest training time', () => {
    expect(pickNewest(undefined, [by('a', 5), by('b', 9), by('c', 7)])).toEqual({ name: 'b' });
  });

  it('breaks a tie of training times by file time, and keeps the first of equal ones', () => {
    expect(pickNewest(undefined, [by('a', 0, 3), by('b', 0, 8)])).toEqual({ name: 'b' });
    expect(pickNewest(undefined, [by('a', 4, 1), by('b', 4, 1)])).toEqual({ name: 'a' });
  });

  it('takes the manifest unless a by-key record is newer than it', () => {
    const manifest = { record: { name: 'manifest' }, time: 10 };
    expect(pickNewest(manifest, [by('a', 10), by('b', 3)])).toEqual({ name: 'manifest' });
    expect(pickNewest(manifest, [by('a', 11)])).toEqual({ name: 'a' });
  });

  it('counts a record from before the time was recorded as oldest', () => {
    expect(pickNewest({ record: { name: 'manifest' }, time: 2 }, [by('old', 0, 99)])).toEqual({ name: 'manifest' });
  });

  it('has no record when the device has no profile at all', () => {
    expect(pickNewest(undefined, [])).toBeUndefined();
  });
});

// A store over an in-memory file system: files are `path -> { json?, mtime }`; the directory of the device is /s/dn2/T.
const fakeFiles = (entries) => ({
  readJson: (path) => entries[path]?.json,
  list: (dir) =>
    Object.keys(entries)
      .filter((p) => p.startsWith(`${dir}/`))
      .map((p) => p.slice(dir.length + 1)),
  isFile: (path) => path in entries,
  exists: (path) => path in entries,
  stamp: (path) => {
    if (!(path in entries)) throw new Error('ENOENT');
    return { mtimeMs: (entries[path].mtime ?? 0) * 1000 };
  },
  realpath: (path) => path,
  removed: [],
  linked: [],
  remove(path) {
    this.removed.push(path);
  },
  linkAtomic(target, link) {
    this.linked.push([target, link]);
  },
});
const D = '/s/dn2/T';
const record = (name, trainedAt) => ({
  profdata: { path: `${D}/profiles/${name}.profdata` },
  trained_at: trainedAt,
  name,
});
const store = (entries, ancestry = () => true) => {
  const files = fakeFiles(entries);
  return { files, store: new ProfileStore({ root: () => '/s', triple: 'T', files, ancestry }) };
};

describe('ProfileStore.findNewest', () => {
  it('takes the by-key record trained last whose profile file exists', () => {
    const { store: s } = store({
      [`${D}/by-key/a.json`]: { json: record('a', 5) },
      [`${D}/by-key/b.json`]: { json: record('b', 9) },
      [`${D}/by-key/c.json`]: { json: record('c', 12) },
      [`${D}/profiles/a.profdata`]: {},
      [`${D}/profiles/b.profdata`]: {},
    });
    expect(s.findNewest('dn2').name).toBe('b');
  });

  it('prefers the manifest unless a by-key record was trained after it, and counts a manifest without a time as written when its file was', () => {
    const entries = {
      [`${D}/manifest.json`]: { json: record('m', 10), mtime: 1 },
      [`${D}/by-key/a.json`]: { json: record('a', 11) },
      [`${D}/profiles/a.profdata`]: {},
      [`${D}/profiles/m.profdata`]: {},
    };
    expect(store(entries).store.findNewest('dn2').name).toBe('a');
    entries[`${D}/by-key/a.json`].json = record('a', 9);
    expect(store(entries).store.findNewest('dn2').name).toBe('m');
    entries[`${D}/manifest.json`] = { json: { ...record('m', undefined) }, mtime: 5 };
    entries[`${D}/by-key/a.json`].json = record('a', 4);
    expect(store(entries).store.findNewest('dn2').name).toBe('m');
    entries[`${D}/by-key/a.json`].json = record('a', 6);
    expect(store(entries).store.findNewest('dn2').name).toBe('a');
  });

  it('skips a manifest whose profile file is gone, so the link never loses its target to it', () => {
    const { store: s } = store({
      [`${D}/manifest.json`]: { json: record('m', 10), mtime: 1 },
      [`${D}/by-key/a.json`]: { json: record('a', 5) },
      [`${D}/profiles/a.profdata`]: {},
    });
    expect(s.findNewest('dn2').name).toBe('a');
  });

  it('ignores a newer record trained on a branch, and counts a record without the field as trained on main', () => {
    const { store: s } = store({
      [`${D}/by-key/a.json`]: { json: record('a', 5) },
      [`${D}/by-key/b.json`]: { json: { ...record('b', 9), on_main: false, trained_commit: 'abc' } },
      [`${D}/profiles/a.profdata`]: {},
      [`${D}/profiles/b.profdata`]: {},
    });
    expect(s.findNewest('dn2').name).toBe('a');
    expect(s.findByKey('dn2', 'b').name).toBe('b');
    expect(isOnMain({}, () => false)).toBe(true);
    expect(isOnMain({ on_main: false })).toBe(false);
  });

  it('asks the ancestry of a record with a commit and no on_main, once per commit, and only then', () => {
    const asked = [];
    const { store: s } = store(
      {
        [`${D}/by-key/a.json`]: { json: record('a', 5) },
        [`${D}/by-key/b.json`]: { json: { ...record('b', 9), trained_commit: 'feed' } },
        [`${D}/by-key/c.json`]: { json: { ...record('c', 7), trained_commit: 'feed' } },
        [`${D}/by-key/d.json`]: { json: { ...record('d', 3), on_main: true, trained_commit: 'cafe' } },
        [`${D}/profiles/a.profdata`]: {},
        [`${D}/profiles/b.profdata`]: {},
        [`${D}/profiles/c.profdata`]: {},
        [`${D}/profiles/d.profdata`]: {},
      },
      (commit) => {
        asked.push(commit);
        return false;
      },
    );
    expect(asked).toEqual([]);
    expect(s.findNewest('dn2').name).toBe('a');
    expect(s.findByKey('dn2', 'b').name).toBe('b');
    expect(asked).toEqual(['feed']);
  });

  it("chooses per device: another device's records do not count", () => {
    const { store: s } = store({
      [`/s/dt2/T/by-key/x.json`]: { json: { ...record('x', 99), profdata: { path: '/s/dt2/T/profiles/x.profdata' } } },
      [`/s/dt2/T/profiles/x.profdata`]: {},
    });
    expect(s.findNewest('dn2')).toBeUndefined();
    expect(s.findNewest('dt2').name).toBe('x');
  });
});

describe('ProfileStore.linkNewest', () => {
  it('links the newest profile trained on main, not a newer branch one', () => {
    const { files, store: s } = store({
      [`${D}/by-key/a.json`]: { json: record('a', 5) },
      [`${D}/by-key/b.json`]: { json: { ...record('b', 9), on_main: false } },
      [`${D}/profiles/a.profdata`]: {},
      [`${D}/profiles/b.profdata`]: {},
    });
    s.linkNewest('dn2');
    expect(files.linked).toEqual([['profiles/a.profdata', `${D}/current.profdata`]]);
  });

  it('links the newest stored profile, whatever the environment says', () => {
    const { files, store: s } = store({
      [`${D}/by-key/a.json`]: { json: record('a', 5) },
      [`${D}/by-key/b.json`]: { json: record('b', 9) },
      [`${D}/profiles/a.profdata`]: {},
      [`${D}/profiles/b.profdata`]: {},
    });
    expect(s.linkNewest('dn2')).toEqual({ link: `${D}/current.profdata`, target: 'profiles/b.profdata' });
    expect(files.linked).toEqual([['profiles/b.profdata', `${D}/current.profdata`]]);
  });

  it('removes the link only when the device has no profile at all', () => {
    const { files, store: s } = store({});
    expect(s.linkNewest('dn2')).toBeUndefined();
    expect(files.removed).toEqual([`${D}/current.profdata`]);
    expect(files.linked).toEqual([]);
  });
});
