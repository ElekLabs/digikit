// The MODULES reply (runtime 0.13.0; with the SERVICE_LIST capability a request whose second body byte has bit 0 set also lists the loaded services, as records of index SERVICE_RECORD_BASE and up with the file hash in the token word and no sections; tests/fixtures/protocol/modules-reply-services.json; with the PAGED_LISTS capability bit 1 asks for the kinds form: every module record up to REC_CEIL, each record with a `u8 kind` after its index and the index the record number, tests/fixtures/protocol/modules-reply-kinds.json): its fixed part per record ends at dsp_len, then `u8 n_sections` and per section `u32 service name hash, u8 n, n words`. The runtime reads no
// meaning into the words; this file does, for the two services a host knows: `machines` (five words) and `fx` (one word per effect row). The fixture
// tests/fixtures/protocol/modules-reply.json is written by the runtime's encoder test and read by every decoder (here and tools/device/dkupload.py).
import { CAP, PROVIDER_MAX, REC_CEIL, SERVICE_RECORD_BASE } from './gen_proto.ts';
import type { DkEffectRow, DkModule, DkService } from './dkupload-core.ts';
import { DkError } from './dk-error.ts';

/** What a host says when the device's MODULES records end at `dsp_len` (a runtime before 0.13.0 does not set the `MODULE_SECTIONS` capability). */
export const OLD_MODULES = 'Update the firmware: this runtime lists modules in an older layout';

/** INFO advertises sections, but the system package on the card answers in the legacy format. */
export class LegacyModulesReplyError extends Error {
  constructor() {
    super(
      'The system package uses an older MODULES layout. Install the matching system package in Transfer → Modules.',
    );
    this.name = 'LegacyModulesReplyError';
  }
}

/** FNV-1a 32 of a service name: the hash a section is named by (`dkheader::name_hash`). */
export function serviceHash(name: string): number {
  let h = 0x811c9dc5;
  for (const c of new TextEncoder().encode(name)) h = Math.imul(h ^ c, 0x01000193) >>> 0;
  return h;
}

const MACHINES = serviceHash('machines');
const FX = serviceHash('fx');

/** The bytes of a record before its sections (index to dsp_len); one more in the kinds form, which has the kind byte after the index. */
export const MODULE_FIXED = 61;

/** The flags byte of a MODULES request (its second body byte): bit 0 lists the services after the modules, bit 1 asks for the kinds form (capability PAGED_LISTS), bit 2 asks for the identity of the system package, bit 3 (with bit 2) for the hash of its file. */
export const MODULES_FLAG = { SERVICES: 1, KINDS: 2, IDENTITY: 4, FILE: 8 } as const;

/** The kind byte of a record in the kinds form. */
const KIND_SERVICE = 1;
const PAGE_HEADER = 18;
const LEGACY_FIXED = 71;

/** The old fixed part includes rows, a type count, faults and a one-bit guard flag. */
function isLegacyPage(b: Uint8Array, n: number): boolean {
  if (n === 0) return false;
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  let at = PAGE_HEADER;
  let previous = -1;
  for (let i = 0; i < n; i++) {
    if (at + LEGACY_FIXED > b.length) return false;
    const index = b[at]!;
    if (index <= previous || index >= SERVICE_RECORD_BASE || !b[at + 1]) return false;
    // The legacy mask can describe only the eight voice rows. Its high byte is the section count in the current layout.
    if (v.getUint32(at + MODULE_FIXED) > 0xff) return false;
    const types = b[at + 65]!;
    at += LEGACY_FIXED + types;
    if (types > 8 || at > b.length || b[at - 1]! > 1) return false;
    previous = index;
  }
  return at === b.length;
}

/** The machines section: the voice rows, the guard's faults, `nt` with the guard flag in bit 8, then the types 0 to 3 and 4 to 7 packed from the low byte. */
function machines(words: number[]): Pick<DkModule, 'rows' | 'types' | 'faults' | 'guard_off'> {
  const [rows = 0, faults = 0, nt = 0, lo = 0, hi = 0] = words;
  const types: number[] = [];
  for (let i = 0; i < Math.min(nt & 0xff, 8); i++) types.push(((i < 4 ? lo : hi) >>> (8 * (i % 4))) & 0xff);
  return { rows, types, faults, guard_off: (nt & 0x100) !== 0 };
}

/** The fx section: a word for each effect row of the module: row (bits 0 to 7), then four bits each of the route it runs on, the saved route, the allowed routes and the default. */
function effects(words: number[]): DkEffectRow[] {
  return words.map((w) => ({
    row: w & 0xff,
    running: (w >>> 8) & 0xf,
    saved: (w >>> 12) & 0xf,
    allowed: (w >>> 16) & 0xf,
    dflt: (w >>> 20) & 0xf,
  }));
}

/** What the system package says about itself: its version and its service ABI. */
export interface PackageIdentity {
  runtime: number;
  svcAbi: number;
  /** The content hash of the package file that runs, as LIST gives it; absent for a package older than it. */
  fileHash?: string;
}

/** The bytes of the identity after the last record of a reply that was asked for it. */
const IDENTITY_BYTES = 8;
/** The bytes of the file's hash after them. */
const FILE_BYTES = 4;

/**
 * The identity in the reply to a MODULES request that asked for it and for no record (start 255). A package older than the identity ignores the
 * flag bit, so its reply ends after the header: null.
 */
export function packageIdentityOf(b: Uint8Array): PackageIdentity | null {
  const tail = b.length - PAGE_HEADER;
  if ((tail !== IDENTITY_BYTES && tail !== IDENTITY_BYTES + FILE_BYTES) || b[17] !== 0) return null;
  const v = new DataView(b.buffer, b.byteOffset + PAGE_HEADER, tail);
  const identity = { runtime: v.getUint32(0), svcAbi: v.getUint32(4) };
  if (tail === IDENTITY_BYTES) return identity;
  return { ...identity, fileHash: v.getUint32(IDENTITY_BYTES).toString(16).padStart(8, '0').padEnd(64, '0') };
}

/** The free bytes of the module arena and of the DSP area, and the largest free piece of each (the head of every MODULES page). */
export interface ModuleSpace {
  arenaFree: number;
  arenaLargest: number;
  dspFree: number;
  dspLargest: number;
}

/**
 * One page of the MODULES reply (the body after the status): the number of listed records and the records of this page. `caps` is the INFO capability word of the
 * device: without the `MODULE_SECTIONS` bit the records are of the older layout and are refused with `OLD_MODULES`, never read as the new one. `kinds` says the request had
 * the kinds flag, so each record has its kind byte and its index is the record number.
 */
export function decodeModulesPage(
  b: Uint8Array,
  caps: number | null,
  kinds = false,
): { total: number; space: ModuleSpace; modules: DkModule[]; services: DkService[] } {
  if (caps === null || ((caps >>> CAP.MODULE_SECTIONS) & 1) === 0) throw new Error(OLD_MODULES);
  const total = b[16]!;
  const n = b[17]!;
  if (b.length >= PAGE_HEADER && total <= REC_CEIL + PROVIDER_MAX && n <= total) {
    const records = decodeRecords(b, n, kinds);
    if (records) {
      const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
      const space = {
        arenaFree: v.getUint32(0),
        arenaLargest: v.getUint32(4),
        dspFree: v.getUint32(8),
        dspLargest: v.getUint32(12),
      };
      return { total, space, ...records };
    }
    if (!kinds && isLegacyPage(b, n)) throw new LegacyModulesReplyError();
  }
  throw new DkError({
    error: 'Malformed MODULES reply. Reconnect and check module support in Transfer.',
    kind: 'protocol',
  });
}

function decodeRecords(
  b: Uint8Array,
  n: number,
  kinds: boolean,
): { modules: DkModule[]; services: DkService[] } | undefined {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  // the kinds form puts a kind byte after the index: every later field is one byte further
  const k = kinds ? 1 : 0;
  const modules: DkModule[] = [];
  const services: DkService[] = [];
  let at = PAGE_HEADER;
  let previous = -1;
  for (let i = 0; i < n; i++) {
    if (at + MODULE_FIXED + k >= b.length) return;
    const index = b[at]!;
    if (index <= previous || index >= (kinds ? REC_CEIL + PROVIDER_MAX : SERVICE_RECORD_BASE + PROVIDER_MAX)) return;
    const service = kinds ? b[at + 1] === KIND_SERVICE : index >= SERVICE_RECORD_BASE;
    if (kinds && b[at + 1]! > KIND_SERVICE) return;
    const name = new TextDecoder().decode(b.subarray(at + 1 + k, at + 33 + k)).split('\0')[0]!;
    const token = v.getUint32(at + 41 + k);
    const sections: Record<string, number[]> = {};
    let p = at + MODULE_FIXED + k;
    const ns = b[p++]!;
    for (let s = 0; s < ns; s++) {
      if (p + 5 > b.length) return;
      const hash = v.getUint32(p);
      const count = b[p + 4]!;
      p += 5;
      if (p + 4 * count > b.length) return;
      const words: number[] = [];
      for (let k = 0; k < count; k++, p += 4) words.push(v.getUint32(p));
      sections[hash.toString(16).padStart(8, '0')] = words;
    }
    if (service) {
      // a service record: the token word is the content hash of the file it was loaded from
      services.push({
        kind: 'service',
        index,
        name,
        version: v.getUint32(at + 33 + k),
        hash: token.toString(16).padStart(8, '0'),
        cf_base: v.getUint32(at + 45 + k),
        cf_size: v.getUint32(at + 49 + k),
      });
      at = p;
      previous = index;
      continue;
    }
    modules.push({
      index,
      name,
      version: v.getUint32(at + 33 + k),
      needs: v.getUint32(at + 37 + k),
      ...(token ? { uiInstance: token } : {}),
      cf_base: v.getUint32(at + 45 + k),
      cf_size: v.getUint32(at + 49 + k),
      dsp_off: v.getUint32(at + 53 + k),
      dsp_len: v.getUint32(at + 57 + k),
      sections,
      ...machines(sections[MACHINES.toString(16).padStart(8, '0')] ?? []),
      effects: effects(sections[FX.toString(16).padStart(8, '0')] ?? []),
    });
    at = p;
    previous = index;
  }
  if (at === b.length) return { modules, services };
}
