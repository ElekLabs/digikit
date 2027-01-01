// Services (.dks files) as dependencies of modules (.dkm): name the NEEDS and PROVIDES of a decoded header table (the decoder is `HeaderReader`), pick the services an
// install needs (dependencies first), refuse a module whose services do not fit, and plan which files a delete takes with it.
// No I/O. The runtime fingerprint and the firmware identity of the device arrive through a seam (RuntimeIdentity).
//
// A service file names the firmware by imports and hooks and holds none of its bytes; the runtime resolves them from the port file whose FW item equals the device's fw_id
// (docs/plans/port-file.md). A service that names the firmware has a hard need of `port`, which is met by a port file of the workbench, never by a service.
import { PROVIDER_MAX, contractRefusal, fmtVersion, runtimeAccepts } from '@digi/dk-session';
import { SERVICE_NAMES } from '../gen_resources.ts';
import type { Needs } from './fit.ts';
import { ROLE_MODULE, ROLE_PORT, ROLE_SERVICE, type HeaderReader } from './header-reader.ts';

/** The name a port file provides: the hard need of `port` is met by a port file (a provider, not a service). */
export const PORT_NAME = 'port';

const abiHex = (h: number) => (h >>> 0).toString(16).padStart(8, '0');

/** What a need names: a service (a `.dks`, a port file or the runtime's own), or a firmware module, the platform capability of the image that no file provides. */
export type NeedKind = 'service' | 'firmware module';

export interface Need {
  kind: NeedKind;
  hash32: number;
  /** Packed major<<16|minor<<8|patch. */
  minVersion: number;
  hard: boolean;
}

export interface ServiceFile {
  stem: string;
  label: string;
  hash32: number;
  version: number;
  /** The ABI fingerprint the service was built for (header word 0x3c); it must equal the runtime's `svc_abi`; 0 (a service in C, no `dk_svc_abi`) is accepted as the loader does. */
  abi: number;
  /** The runtime version the file was built for (header word 0x30 without the trace bit 31), for the refusal text. */
  builtFor: number;
  path: string;
  bytes: Uint8Array;
  file_size: number;
  hash: string;
  needs: Need[];
}

/** A port file of the workbench (`ports/<device>-<version>.dkport`, role 2): built from committed data, no firmware bytes in it. */
export interface PortFile {
  /** The file name without the extension: `<device>-<version>`. */
  stem: string;
  label: string;
  /** The first 8 bytes of the SHA-256 of the stock firmware it is for (its FW item) as 16 hex digits: what the device's INFO `fw_id` is compared with. */
  fw: string;
  path: string;
  bytes: Uint8Array;
  file_size: number;
  hash: string;
}

export interface RuntimeIdentity {
  /** Null when there is no system package to ask: no version is judged. */
  version: number | null;
  /** The runtime's service ABI fingerprint (INFO `svc_abi`); null when the runtime does not report it (not checked). */
  fingerprint: number | null;
  /** The firmware identity of the device (INFO `fw_id`, 16 hex digits); null when the runtime does not report it. */
  fw: string | null;
}

export type ServiceRefusalKind =
  'missing' | 'version' | 'fingerprint' | 'unknown-hash' | 'too-many' | 'no-port' | 'no-table' | 'runtime-build';

export interface ServiceRefusal {
  module: string;
  service: string;
  kind: ServiceRefusalKind;
  need?: string;
  have?: string;
  builtFor?: string;
  runtime?: string;
  /** `no-port`: the firmware identity of the device (16 hex digits), or undefined when the runtime reports none. */
  fw?: string;
  /** `fingerprint`: the runtime's svc_abi and the service file's abi word, 8 lowercase hex digits. */
  runtimeAbi?: string;
  serviceAbi?: string;
  /** `runtime-build`: both versions and what to do, in words (`contractRefusal`). */
  why?: string;
}

export type ServiceState = 'not on device' | 'on device' | 'differs' | 'damaged';

export interface ServiceRef {
  stem: string;
  label: string;
  version: number;
  state: ServiceState;
  size: number;
  /** What a load of the service file takes of the device (the same capacity figures as a module); the fit of a ticked set adds it once. */
  needs?: Needs;
}

/** FNV-1a 32 of the name (packages/dkheader/src/name_hash.rs). */
export function nameHash(s: string): number {
  let h = 0x811c9dc5;
  for (const b of new TextEncoder().encode(s)) {
    h ^= b;
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h >>> 0;
}

/** The NEEDS of a file: the service needs, then the platform capability needs (kind "firmware module": the image meets them, no service does). [] when the file has no header table. */
export function readNeeds(reader: HeaderReader, bytes: Uint8Array): Need[] {
  const t = reader.header(bytes)?.table;
  if (!t) return [];
  const of =
    (kind: NeedKind) =>
    (n: [number, number, boolean]): Need => ({
      kind,
      hash32: n[0],
      minVersion: n[1],
      hard: n[2],
    });
  return [...t.needs.map(of('service')), ...t.platformNeeds.map(of('firmware module'))];
}

/**
 * Why a module file's header table cannot be read (an older or newer packer, a damaged table), or null when it can. Such a file states no needs, and the loader refuses it
 * (E_CONTRACT for a table of another version). A file with no header at all, or another role, is not judged here.
 */
export function tableProblem(reader: HeaderReader, bytes: Uint8Array): string | null {
  const h = reader.header(bytes);
  return h?.role === ROLE_MODULE && !h.table ? (h.tableError ?? 'no header table') : null;
}

/** The runtime word of a file (header word 0x30: the runtime version it was built for, and the trace flag); 0 for a file with no header. */
export const builtRuntime = (reader: HeaderReader, bytes: Uint8Array): number => reader.header(bytes)?.runtime ?? 0;

/** A module file as `resolveServices` judges it, known by `id`. */
export const moduleFacts = (reader: HeaderReader, id: string, bytes: Uint8Array) => ({
  id,
  needs: readNeeds(reader, bytes),
  tableProblem: tableProblem(reader, bytes),
  builtRuntime: builtRuntime(reader, bytes),
});

/** The first PROVIDES item of a file (hash, version); null when there is none. */
export function readProvides(reader: HeaderReader, bytes: Uint8Array): { hash32: number; version: number } | null {
  const p = reader.header(bytes)?.table?.provides[0];
  return p ? { hash32: p[0], version: p[1] } : null;
}

/** The service a .dks file holds: header role word 1 and a PROVIDES item; null otherwise. */
export function serviceFileOf(reader: HeaderReader, stem: string, bytes: Uint8Array, hash: string): ServiceFile | null {
  const h = reader.header(bytes);
  if (h?.role !== ROLE_SERVICE) return null;
  const p = h.table?.provides[0];
  if (!p) return null;
  return {
    stem,
    label: `${stem} service`,
    hash32: p[0],
    version: p[1],
    abi: h.abi,
    builtFor: h.runtime & 0x7fffffff,
    path: `services/${stem}.dks`,
    bytes,
    file_size: bytes.length,
    hash,
    needs: readNeeds(reader, bytes),
  };
}

/** The FW item of a port file (the first 8 bytes of the stock firmware's SHA-256) as 16 hex digits; null when there is none. */
export function readFw(reader: HeaderReader, bytes: Uint8Array): string | null {
  return reader.header(bytes)?.table?.fw ?? null;
}

/** The port file a .dkport holds: header role word 2, a PROVIDES item and a FW item; null otherwise. */
export function portFileOf(reader: HeaderReader, stem: string, bytes: Uint8Array, hash: string): PortFile | null {
  const h = reader.header(bytes);
  if (h?.role !== ROLE_PORT) return null;
  const fw = h.table?.fw;
  if (!fw || h.table?.provides[0]?.[0] !== nameHash(PORT_NAME)) return null;
  return { stem, label: `${stem} port file`, fw, path: `ports/${stem}.dkport`, bytes, file_size: bytes.length, hash };
}

function fmt(v: number): string {
  return `${(v >>> 16) & 0xff}.${(v >>> 8) & 0xff}`;
}

/** The loader's rule for a service (`provider_meets` of runtime/core/abi/src/version.rs): below 1.0 the same minor and a patch not older, from 1.0 the same major and not
 * older; a need with no version (0) takes any. A service of another 0.x minor may have dropped what the module calls. */
function providerFits(have: number, min: number): boolean {
  if (min >>> 16 === 0) return min === 0 || (have >>> 8 === min >>> 8 && (have & 255) >= (min & 255));
  return versionFits(have, min);
}

/** The runtime itself: same major, minor not older; a need with no version (0) takes any. */
function versionFits(have: number, min: number): boolean {
  return min === 0 || (have >>> 16 === min >>> 16 && have >>> 0 >= min >>> 0);
}

function hex(h: number): string {
  return `0x${(h >>> 0).toString(16).padStart(8, '0')}`;
}

/** The services each module needs (dependencies first), the install order of all of them, and the refusals.
 * A refused module is not in `byModule` and adds nothing to `order`; the others still resolve. */
export interface ResolvedServices {
  byModule: Map<string, ServiceFile[]>;
  order: ServiceFile[];
  /** The port file for the device's firmware, when a chosen service needs one; null otherwise. */
  port: PortFile | null;
  refused: ServiceRefusal[];
}

const PORT_HASH = nameHash(PORT_NAME);

/**
 * Whether a service file of this workbench fits the runtime `rt`, which is the system package's (`deviceRuntime`). The one question of everyone who
 * writes a service to a card. An `rt` that says nothing is not judged here.
 */
export function serviceFits(s: Pick<ServiceFile, 'abi' | 'builtFor'>, rt: RuntimeIdentity): boolean {
  if (rt.version === null) return true;
  if (s.builtFor && !runtimeAccepts(rt.version, s.builtFor)) return false;
  // abi 0: the file defines no `dk_svc_abi` (a service in C); the runtime's loader accepts it too (RealRegistry::abi_ok)
  return rt.fingerprint === null || s.abi === 0 || s.abi === rt.fingerprint;
}

/**
 * Whether this workbench's port files may be written for the runtime `rt`. A port file states no version and no ABI, and it serves the services of
 * the build it is from: it goes where they fit. Else the card keeps its own, as it keeps its services.
 */
export const portsFit = (services: readonly Pick<ServiceFile, 'abi' | 'builtFor'>[], rt: RuntimeIdentity): boolean =>
  services.length === 0 || services.some((s) => serviceFits(s, rt));

export function resolveServices(
  mods: {
    id: string;
    needs: Need[];
    /** `tableProblem`: the module is refused, its needs are unknown. */ tableProblem?: string | null;
    /** The runtime word of its file; absent for a module that is not built yet. */ builtRuntime?: number;
  }[],
  set: ServiceFile[],
  rt: RuntimeIdentity,
  runtimeServices: Set<number>,
  ports: PortFile[] = [],
): ResolvedServices {
  /** The port file of the device's firmware (the match is on the FW item, not on the file name). */
  const port = rt.fw === null ? undefined : ports.find((p) => p.fw === rt.fw);
  const provider = new Map<number, ServiceFile>();
  for (const s of set) {
    const o = provider.get(s.hash32);
    if (!o || s.version > o.version) provider.set(s.hash32, s);
  }
  const byModule = new Map<string, ServiceFile[]>();
  const order: ServiceFile[] = [];
  const refused: ServiceRefusal[] = [];
  const chosen = new Set<ServiceFile>();

  // The closure of one module in dependency order, or the refusal.
  const closure = (id: string, needs: Need[]): ServiceFile[] | ServiceRefusal => {
    const out: ServiceFile[] = [];
    const seen = new Set<ServiceFile>();
    const visit = (ns: Need[]): ServiceRefusal | null => {
      for (const n of ns) {
        if (!n.hard || n.kind === 'firmware module') continue;
        if (n.hash32 === PORT_HASH) {
          if (!port)
            return { module: id, service: PORT_NAME, kind: 'no-port', ...(rt.fw === null ? {} : { fw: rt.fw }) };
          continue;
        }
        if (runtimeServices.has(n.hash32)) {
          if (rt.version !== null && !versionFits(rt.version, n.minVersion)) {
            const format = n.minVersion & 255 ? fmtVersion : fmt;
            return {
              module: id,
              service: 'runtime',
              kind: 'version',
              need: format(n.minVersion),
              have: format(rt.version),
            };
          }
          continue;
        }
        const s = provider.get(n.hash32);
        if (!s)
          return { module: id, service: SERVICE_NAMES.get(n.hash32 >>> 0) ?? hex(n.hash32), kind: 'unknown-hash' };
        if (!providerFits(s.version, n.minVersion))
          return { module: id, service: s.stem, kind: 'version', need: fmt(n.minVersion), have: fmt(s.version) };
        if (rt.version !== null && !serviceFits(s, rt))
          return {
            module: id,
            service: s.stem,
            kind: 'fingerprint',
            runtime: fmtVersion(rt.version),
            builtFor: fmtVersion(s.builtFor),
            ...(rt.fingerprint !== null && { runtimeAbi: abiHex(rt.fingerprint) }),
            serviceAbi: abiHex(s.abi),
          };
        if (seen.has(s)) continue;
        seen.add(s);
        const r = visit(s.needs);
        if (r) return r;
        out.push(s);
      }
      return null;
    };
    return visit(needs) ?? out;
  };

  // a chosen module that hard-needs the port file itself (not through a service) puts it on the card too
  let portDirect = false;
  for (const m of mods) {
    if (m.tableProblem) {
      refused.push({ module: m.id, service: 'header table', kind: 'no-table', need: m.tableProblem });
      continue;
    }
    // the loader's own rule on the runtime word: the load would refuse the file (E_CONTRACT)
    if (rt.version !== null && m.builtRuntime && !runtimeAccepts(rt.version, m.builtRuntime)) {
      const why = contractRefusal({ built: m.builtRuntime, device: rt.version });
      refused.push({ module: m.id, service: 'runtime', kind: 'runtime-build', why });
      continue;
    }
    const r = closure(m.id, m.needs);
    if (!Array.isArray(r)) {
      refused.push(r);
      continue;
    }
    const union = new Set([...chosen, ...r]);
    // the port file takes a provider slot when a service needs it
    const direct: boolean = portDirect || m.needs.some((n) => n.hard && n.hash32 === PORT_HASH);
    const needsPort = (files: Iterable<ServiceFile>) =>
      direct || [...files].some((s) => s.needs.some((n) => n.hard && n.hash32 === PORT_HASH));
    if (union.size + (needsPort(union) ? 1 : 0) > PROVIDER_MAX) {
      const extra = r.find((s) => !chosen.has(s))!;
      refused.push({ module: m.id, service: extra.stem, kind: 'too-many' });
      continue;
    }
    portDirect = direct;
    for (const s of r)
      if (!chosen.has(s)) {
        chosen.add(s);
        order.push(s);
      }
    byModule.set(m.id, r);
  }
  return {
    byModule,
    order,
    port:
      port &&
      portsFit(set, rt) &&
      (portDirect || [...chosen].some((s) => s.needs.some((n) => n.hard && n.hash32 === PORT_HASH)))
        ? port
        : null,
    refused,
  };
}

/** The files a delete takes: each .dks and .dkport no remaining .dkm hard-needs goes with the modules that used it; a provider that is still needed
 * is kept (named with the modules that need it), and deleting a needed provider alone is refused. A service hash is `nameHash(stem)`; every `.dkport` provides `port`. */
export function planDelete(
  card: { path: string; needs: Need[] }[],
  paths: string[],
): {
  delete: string[];
  kept: { path: string; by: string[] }[];
  refused: { path: string; by: string[] }[];
} {
  const chosen = new Set(paths);
  const isProvider = (p: string) => p.endsWith('.dks') || p.endsWith('.dkport');
  const stemOf = (p: string) => p.replace(/^.*\//, '').replace(/\.dks$/, '');
  const hashOf = (p: string) => (p.endsWith('.dkport') ? PORT_HASH : nameHash(stemOf(p)));
  const providers = new Map<number, { path: string; needs: Need[] }[]>();
  for (const c of card)
    if (isProvider(c.path)) providers.set(hashOf(c.path), [...(providers.get(hashOf(c.path)) ?? []), c]);

  // The provider paths a file reaches through hard needs.
  const reach = (needs: Need[]): Set<string> => {
    const out = new Set<string>();
    const walk = (ns: Need[]) => {
      for (const n of ns) {
        if (!n.hard) continue;
        for (const s of providers.get(n.hash32) ?? []) {
          if (out.has(s.path)) continue;
          out.add(s.path);
          walk(s.needs);
        }
      }
    };
    walk(needs);
    return out;
  };

  const modules = card.filter((c) => !isProvider(c.path));
  const remaining = modules.filter((m) => !chosen.has(m.path));
  const deleted = modules.filter((m) => chosen.has(m.path));
  const usedBy = new Map<string, string[]>();
  // reach walks the needs of the providers too, so the port file a remaining module's service needs is used by that module
  for (const m of remaining) for (const p of reach(m.needs)) usedBy.set(p, [...(usedBy.get(p) ?? []), m.path]);

  const del = new Set<string>(paths.filter((p) => !isProvider(p)));
  const kept: { path: string; by: string[] }[] = [];
  const refused: { path: string; by: string[] }[] = [];
  const freed = new Set<string>();
  for (const m of deleted) for (const p of reach(m.needs)) freed.add(p);
  for (const p of paths) if (isProvider(p)) freed.add(p);
  for (const p of freed) {
    const by = usedBy.get(p);
    if (!by) del.add(p);
    else if (chosen.has(p)) refused.push({ path: p, by });
    else kept.push({ path: p, by });
  }
  return { delete: paths.filter((p) => del.has(p)).concat([...del].filter((p) => !chosen.has(p))), kept, refused };
}
