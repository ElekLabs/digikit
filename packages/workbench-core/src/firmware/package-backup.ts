// The copy of the old system package and of the card files that an update replaces: what the way back writes. One per device model, in a BlobStore
// (the browser and the desktop app: IndexedDB; the command line: a folder). It is there from before the first write of an update until the new
// package has started once. The first package that was kept stays: a later, unfinished update does not replace it, because only that one is known to
// start.
import type { DkInfoFull } from '@digi/dk-session';
import type { BlobStore } from '../blob-store.ts';

export interface CopiedFile {
  path: string;
  bytes: Uint8Array;
}

export interface PackageCopy {
  package: Uint8Array;
  files: CopiedFile[];
}

/** What a copy belongs to: the device model and the flashed core. After a flash of another core the old package is not offered. */
export type CopyOwner = Pick<DkInfoFull, 'port' | 'core_name' | 'runtime'>;

const core = (of: CopyOwner): string => of.core_name ?? String(of.runtime);

/** One value: u32be length of the JSON head, the head, the package, then each file. One `put` keeps or replaces the whole copy. */
function encode(owner: string, copy: PackageCopy): Uint8Array {
  const head = new TextEncoder().encode(
    JSON.stringify({
      core: owner,
      package: copy.package.length,
      files: copy.files.map((f) => ({ path: f.path, size: f.bytes.length })),
    }),
  );
  const parts = [copy.package, ...copy.files.map((f) => f.bytes)];
  const out = new Uint8Array(4 + head.length + parts.reduce((n, p) => n + p.length, 0));
  new DataView(out.buffer).setUint32(0, head.length);
  let at = 4;
  for (const part of [head, ...parts]) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

function decode(bytes: Uint8Array): { core: string; copy: PackageCopy } {
  let at = 4 + new DataView(bytes.buffer, bytes.byteOffset).getUint32(0);
  const head = JSON.parse(new TextDecoder().decode(bytes.subarray(4, at))) as {
    core: string;
    package: number;
    files: { path: string; size: number }[];
  };
  const take = (size: number) => bytes.slice(at, (at += size));
  const pkg = take(head.package);
  return {
    core: head.core,
    copy: { package: pkg, files: head.files.map((f) => ({ path: f.path, bytes: take(f.size) })) },
  };
}

export function createPackageBackup(store: BlobStore) {
  async function read(of: CopyOwner): Promise<PackageCopy | undefined> {
    const bytes = await store.get(of.port);
    if (!bytes) return undefined;
    const held = decode(bytes);
    return held.core === core(of) ? held.copy : undefined;
  }
  return {
    /** The copy for this device and core. */
    read,
    /** Keep `pkg` and `files`. A copy that is there keeps its package and its files; only paths that it does not hold are added. */
    async keep(of: CopyOwner, pkg: Uint8Array, files: CopiedFile[]): Promise<void> {
      const held = await read(of);
      const have = new Set(held?.files.map((f) => f.path));
      const copy = {
        package: held?.package ?? pkg,
        files: [...(held?.files ?? []), ...files.filter((f) => !have.has(f.path))],
      };
      await store.put(of.port, encode(core(of), copy));
    },
    /** The new package has started: the copy is not needed. */
    async release(of: CopyOwner): Promise<void> {
      await store.delete(of.port);
    },
  };
}
export type PackageBackup = ReturnType<typeof createPackageBackup>;
