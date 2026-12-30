// Whether a library entry can be installed on a target: one state per entry, with the reasons when it cannot. The checks are the existing ones and
// live where they were (service id and version, service ABI, port file and the runtime version a file was built for: modules/services.ts
// `resolveServices`; the header table of an older runtime: `hasHeaderTable` below, which asks the header decoder); this file only gathers their
// answers in one shape.
import { contractRefusal, runtimeAccepts } from '@digi/dk-session';
import type { HeaderReader } from '../modules/header-reader.ts';
import type { ManifestNeed } from './manifest.ts';
import {
  builtRuntime,
  nameHash,
  readNeeds,
  resolveServices,
  type Need,
  type PortFile,
  type RuntimeIdentity,
  type ServiceFile,
  type ServiceRefusal,
} from '../modules/services.ts';

/** What to tell a person about a file with no header table or another table version: it was built for an older runtime (the loader's E_CONTRACT). */
export const OLDER_RUNTIME_TEXT = 'module built for an older runtime: rebuild it';

/** Whether the bytes (the header and the table behind it) carry the header table of this runtime; false means `OLDER_RUNTIME_TEXT`. */
export function hasHeaderTable(reader: HeaderReader, f: Uint8Array): boolean {
  return reader.header(f)?.table != null;
}

/** One reason an entry is refused. */
export type CompatibilityReason =
  /** A service the module needs is missing, too old, built for another ABI, or does not fit the provider slots. */
  | { why: 'service'; refusal: ServiceRefusal }
  /** The file has no header table of this runtime. */
  | { why: 'older-runtime'; text: string }
  /** The runtime of the device does not load a file built for that runtime version. */
  | { why: 'runtime-version'; text: string }
  /** A `.dkmod` that lists devices and not the target's. */
  | { why: 'device'; text: string }
  /** The module did not compile for the target; `text` is the compiler's log (an install's, not a listing's). */
  | { why: 'compile'; text: string };

export type Compatibility =
  | { kind: 'ok' }
  | { kind: 'refused'; reasons: CompatibilityReason[] }
  /** Nothing to check against (no target connected). */
  | { kind: 'unchecked' };

export const OK: Compatibility = { kind: 'ok' };
export const UNCHECKED: Compatibility = { kind: 'unchecked' };

export function refused(...reasons: CompatibilityReason[]): Compatibility {
  return { kind: 'refused', reasons };
}

/** What the checks need of the target: its runtime, and the services and port files the app can install for it. */
export interface CompatibilityTarget {
  identity: RuntimeIdentity;
  services: ServiceFile[];
  ports: PortFile[];
  /** The name hashes of the services the runtime itself provides (no `.dks` file). */
  runtimeServices: Set<number>;
}

/** The service refusal among an entry's reasons, if any. */
export function serviceRefusalOf(c: Compatibility | undefined): ServiceRefusal | undefined {
  if (c?.kind !== 'refused') return undefined;
  for (const r of c.reasons) if (r.why === 'service') return r.refusal;
  return undefined;
}

/** The version `major.minor.patch` as the header table holds it (one byte each); 0 for text that is not one. */
export function versionWord(text: string): number {
  const p = text.split('.').map(Number);
  if (p.length !== 3 || p.some((n) => !Number.isInteger(n) || n < 0 || n > 255)) return 0;
  return (p[0]! << 16) | (p[1]! << 8) | p[2]!;
}

/** The hard needs a manifest declares (`[[service_import]]`), in the form of a header table's NEEDS. */
export const needsOfManifest = (needs: readonly ManifestNeed[]): Need[] =>
  needs.map((n) => ({
    kind: 'service',
    hash32: nameHash(n.service),
    minVersion: versionWord(n.min_version),
    hard: true,
  }));

/** A module the checks look at: a built file (its bytes give the needs and the header table) or a source module (the needs its manifest declares). */
export type Checked =
  { id: string; bytes: Uint8Array; needs?: undefined } | { id: string; bytes?: undefined; needs: Need[] };

/**
 * The compatibility of each module (by id) with the target: the service resolution of all of them together (a module that is chosen first
 * can take a provider slot from a later one), and, for a built file, the header table of its file. A source module has no file yet: only the needs its
 * manifest declares are checked, the rest at the install, after the compile. Without a target every module is `unchecked`.
 */
export function checkModules(
  reader: HeaderReader,
  modules: Checked[],
  target: CompatibilityTarget | undefined,
): Map<string, Compatibility> {
  const out = new Map<string, Compatibility>();
  if (!target) {
    for (const m of modules) out.set(m.id, UNCHECKED);
    return out;
  }
  const { refused: refusals } = resolveServices(
    modules.map((m) =>
      m.bytes
        ? { id: m.id, needs: readNeeds(reader, m.bytes), builtRuntime: builtRuntime(reader, m.bytes) }
        : { id: m.id, needs: m.needs },
    ),
    target.services,
    target.identity,
    target.runtimeServices,
    target.ports,
  );
  for (const m of modules) {
    const reasons: CompatibilityReason[] = [];
    if (m.bytes && !hasHeaderTable(reader, m.bytes)) reasons.push({ why: 'older-runtime', text: OLDER_RUNTIME_TEXT });
    const r = refusals.find((x) => x.module === m.id);
    if (r) reasons.push({ why: 'service', refusal: r });
    out.set(m.id, reasons.length ? refused(...reasons) : OK);
  }
  return out;
}

/** The compatibility of a file already on the card: its header table says whether it fits this runtime, and, when the version `device` of the runtime is known, its runtime word. */
export function checkCardFile(reader: HeaderReader, header: Uint8Array, device?: number): Compatibility {
  if (!hasHeaderTable(reader, header)) return refused({ why: 'older-runtime', text: OLDER_RUNTIME_TEXT });
  const built = builtRuntime(reader, header);
  if (device === undefined || runtimeAccepts(device, built)) return OK;
  return refused({ why: 'runtime-version', text: `module ${contractRefusal({ built, device })}` });
}
