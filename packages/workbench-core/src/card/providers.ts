// Which service and port files a card must have, and which of them are written: the one rule of the card step, of Install and of a live Load. The
// files that the modules in `needed` need have to be there. Every other one that the card holds and the library has is brought to the library's
// build. A file of ours is replaced only when our build fits the package (fit.ts), and none while an update keeps old files. Pure.
import { fileHashHex, type DkEntry, type DkInfoFull } from '@digi/dk-session';
import type { RuntimeIdentity, ServiceFile, PortFile } from '../modules/services.ts';
import type { InstallDeps } from '../modules/transfer-types.ts';
import { leafName, servicePath, SERVICE_EXT } from './paths.ts';
import { buildFits, portsFit } from './fit.ts';

/** The input of Install and of a live Load: the services with the caller's answer to `mayReplace`. */
export type ProviderDeps = InstallDeps & {
  /** False while an update keeps old files: then no file of the card is replaced. */
  mayReplace: (info: DkInfoFull) => Promise<boolean>;
};

export type NotUpdatedReason =
  'no build for this version' | 'did not build' | 'no matching service' | 'needs the update' | 'copy' | 'unreadable';

export interface NotUpdated {
  name: string;
  reason: NotUpdatedReason;
}

/** One file to write. `replaces` is the size of the file at the path now (0: none). */
export interface CardWrite {
  id: string;
  path: string;
  bytes: Uint8Array;
  replaces: number;
  kind?: 'service';
}

/** A file the card must have. `listed`: LIST says it holds the bytes already; it is read back before that is believed. */
export type Wanted = CardWrite & { listed: boolean };

/** The card file at `path` (`there`, when the card has one) for `bytes`. */
export const wanted = (
  id: string,
  path: string,
  bytes: Uint8Array,
  there: Pick<DkEntry, 'size' | 'hash'> | undefined,
): Wanted => ({
  id,
  path,
  bytes,
  replaces: there?.size ?? 0,
  listed: !!there && there.size === bytes.length && there.hash === fileHashHex(bytes),
});

export function planProviders(input: {
  /** The service and port files of the card. */
  held: readonly DkEntry[];
  deps: InstallDeps;
  /** What the modules of this run need (`resolveModules`): dependencies first. */
  needed: { order: ServiceFile[]; port: PortFile | null };
  target: RuntimeIdentity;
  mayReplace: boolean;
}): { files: Wanted[]; notUpdated: NotUpdated[] } {
  const { deps, needed, target, mayReplace } = input;
  const held = new Map(input.held.map((c) => [c.path, c]));
  // a package that cannot say what it is takes nothing over what is there; what is needed and missing is still brought
  const replaces = mayReplace && target.version !== null;
  const files: Wanted[] = [];
  const notUpdated: NotUpdated[] = [];
  const add = (id: string, path: string, bytes: Uint8Array): void => {
    const file: Wanted = { ...wanted(id, path, bytes, held.get(path)), kind: 'service' };
    if (files.some((f) => f.path === path)) return;
    if (file.listed || mayReplace || !held.has(path)) files.push(file);
  };
  /** A file of the card that is not ours byte for byte, and our build does not fit the package: it stays. */
  const stays = (name: string, path: string, bytes: Uint8Array): void => {
    const there = held.get(path);
    if (there && there.hash !== fileHashHex(bytes)) notUpdated.push({ name, reason: 'needs the update' });
  };
  // the port file first: the services resolve their firmware names from it
  for (const p of deps.ports)
    if (needed.port?.path === p.path) add(p.stem, p.path, p.bytes);
    else if (!portsFit(deps.services, target)) stays(`${p.stem} port file`, p.path, p.bytes);
    else if (replaces && held.has(p.path)) add(p.stem, p.path, p.bytes);
  for (const s of needed.order) add(s.stem, servicePath(s.stem), s.bytes);
  for (const s of deps.services) {
    const path = servicePath(s.stem);
    if (needed.order.some((n) => n.stem === s.stem)) continue;
    if (!buildFits(s, target)) stays(`${s.stem} service`, path, s.bytes);
    else if (replaces && held.has(path)) add(s.stem, path, s.bytes);
  }
  for (const c of held.values())
    if (c.path.endsWith(SERVICE_EXT) && !deps.services.some((s) => servicePath(s.stem) === c.path))
      notUpdated.push({ name: `${leafName(c.path)} service`, reason: 'no build for this version' });
  return { files, notUpdated };
}
