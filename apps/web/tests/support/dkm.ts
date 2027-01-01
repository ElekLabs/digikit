// Fake modules and the needs stand-in of the Transfer logic tests (dktransfer.test.ts, dktransfer.wasm.test.ts).
import type { ProviderDeps } from '@digi/workbench-core/card/providers.ts';
import { fileHashHex, RECORD_KIND, RECORD_SERVICE, TABLE_VERSION } from '@digi/dk-session';
import type { FitReader, Needs } from '@digi/workbench-core/modules/fit.ts';
import { FakeHeaders } from '@digi/workbench-core/modules/fake-headers.ts';
import { libraryModule } from '@digi/workbench-core/modules/dktransfer.ts';
import type { BuiltModule, InstallableModule } from '@digi/workbench-core/modules/transfer-types.ts';
import {
  nameHash,
  portFileOf,
  serviceFileOf,
  type PortFile,
  type ServiceFile,
} from '@digi/workbench-core/modules/services.ts';

export interface DkmOptions {
  machine?: number;
  fx?: number;
  /** The number of LFO shape keys (the lfo service's shape kind). */
  lfo?: number;
  size?: number;
  dsp?: number;
  version?: number;
  salt?: number;
  /** The header table version (default TABLE_VERSION). */
  tableVersion?: number;
  /** The role word at header 0x38: 0 module, 1 service (default 0). */
  role?: number;
}

/** The stand-in for the header decoder that the fake files of these tests are declared to (`dkm` adds each one it builds). */
export const headers = new FakeHeaders();

/** A .dkm with a valid header (docs/design/digikit-dkm.md) of `size` bytes; `headers` knows what it decodes to. */
export function dkm(
  name: string,
  {
    machine = 0,
    fx = 0,
    lfo = 0,
    size = 700,
    dsp = 0,
    version = 0x000102,
    salt = 0,
    tableVersion = TABLE_VERSION,
    role = 0,
  }: DkmOptions = {},
): Uint8Array {
  const b = new Uint8Array(size);
  b.set([0x44, 0x4b, 0x4d, 0x46], 0);
  new DataView(b.buffer).setUint32(8, size);
  new DataView(b.buffer).setUint32(0x34, version);
  b.set(Buffer.from(name), 0x40);
  new DataView(b.buffer).setUint32(0x64, 100);
  new DataView(b.buffer).setUint32(0x68, 20);
  new DataView(b.buffer).setUint32(0x9c, dsp);
  for (let i = 0xa0; i < size; i++) b[i] = (i * 31 + salt) & 255;
  b[0x70] = salt;
  // the header table (header 0x90/0x94): magic DKTB, the version, then a KEYS entry (tag 3) with a group (service hash, local kind, n, keys) for each kind that has keys
  const groups: [keyof typeof RECORD_KIND, number][] = [];
  if (machine) groups.push(['MACHINE', machine]);
  if (fx) groups.push(['EFFECT', fx]);
  if (lfo) groups.push(['LFO_SHAPE', lfo]);
  const v = new DataView(b.buffer);
  let at = 0xa0;
  v.setUint32(at, 0x444b5442);
  v.setUint16(at + 4, tableVersion);
  v.setUint32(0x38, role);
  v.setUint16(at + 6, groups.length ? 1 : 0);
  at += 8;
  if (groups.length) {
    const len = groups.reduce((n, g) => n + 12 + 4 * g[1], 0);
    v.setUint16(at, 3);
    v.setUint16(at + 2, groups.length);
    v.setUint32(at + 4, len);
    at += 8;
    b.fill(0, at, at + len);
    for (const [kind, n] of groups) {
      v.setUint32(at, RECORD_SERVICE[kind]);
      v.setUint32(at + 4, RECORD_KIND[kind]);
      v.setUint32(at + 8, n);
      at += 12 + 4 * n;
    }
  }
  v.setUint32(0x90, 0xa0);
  v.setUint32(0x94, at - 0xa0);
  const current = tableVersion === TABLE_VERSION;
  headers.add(b, {
    role,
    version,
    size,
    group: !current
      ? null
      : role === 1
        ? 'Services'
        : machine
          ? 'Machines'
          : fx
            ? 'Effects'
            : lfo
              ? 'LFO shapes'
              : 'Tools',
    table: current
      ? { groups: groups.map(([kind, n]) => [RECORD_SERVICE[kind], RECORD_KIND[kind], Array(n).fill(0)]) }
      : null,
  });
  return b;
}

/** `libraryModule` of a file whose header table the test expects to be read: it has a store path. */
export async function installableModule(
  ...args: Parameters<typeof libraryModule>
): Promise<(InstallableModule & BuiltModule) | null> {
  const m = await libraryModule(...args);
  if (m?.group === null) throw new Error(`${m.id} has no readable header table`);
  return m;
}

/**
 * The needs reader of these tests. The needs are inferred by Rust (packages/dkheader, through patchkit.wasm: dkneeds.wasm.test.ts runs the real one on
 * real files); a fake module here has only a header, so a stand-in gives the fit logic its input: the arena block of image 100 and bss 20, and the
 * DSP area the fake's DSP size word holds.
 */
export const needsOf = (b: Uint8Array): Needs & { file_size: number } => {
  const dsp = new DataView(b.buffer, b.byteOffset, b.length).getUint32(0x9c);
  return { file_size: b.length, ARENA: 120, DSP_AREA: dsp, DSP_ALIGN: dsp ? 8 : 0 };
};

/**
 * A fit rule that finds every module fits, for the host tests that need a reader but do not judge fit (the rule is Rust, run for real by the
 * `*.wasm.test.ts` files).
 */
export const everythingFits: FitReader = {
  fit: ({ needs }) => ({ each: needs.map(() => null), set: null, line: '' }),
};

// --- services and port files: a .dks provides one service; a module or a service lists the services it needs in the NEEDS entry of its header table ---
export const V1_0 = 0x010000;
export const V1_2 = 0x010200;

/** A file of the module format that decodes (`headers`) with `role` in header word 0x38, NEEDS (hash, min version, hard) and PROVIDES (hash, version). Files that differ in what they need differ in bytes. */
export function withTable(
  base: Uint8Array,
  role: number,
  needs: [number, number, boolean][],
  provides?: [number, number],
): Uint8Array {
  const b = base.slice();
  new DataView(b.buffer).setUint32(0x38, role);
  const stamp = JSON.stringify([role, needs, provides]);
  for (let i = 0; i < stamp.length; i++) b[0x71 + (i % 15)] ^= stamp.charCodeAt(i);
  headers.derive(base, b, {
    role,
    ...(role === 1 ? { group: 'Services' as const } : {}),
    table: { needs, provides: provides ? [provides] : [] },
  });
  return b;
}

/** An unbound service file of the workbench: `stem` provides the service of that name. */
export function service(stem: string, needs: [number, number, boolean][] = []): ServiceFile {
  const bytes = withTable(dkm(`svc/${stem}`, { size: 800 }), 1, needs, [nameHash(stem), V1_2]);
  return serviceFileOf(headers, stem, bytes, fileHashHex(bytes))!;
}

/** A module that hard-needs the services (by stem). */
export const needing = (name: string, stems: string[]): Uint8Array =>
  withTable(
    dkm(name, { machine: 1, size: 900 }),
    0,
    stems.map((s) => [nameHash(s), V1_0, true]),
  );

/** The firmware identity of the fake device (INFO `fw_id`) and of another firmware. */
export const FW = '0102030405060708';
export const FW_OTHER = 'a1a2a3a4a5a6a7a8';

/** A port file of the workbench for the firmware `fw` (role 2: PROVIDES `port` and the FW item). */
export function portFile(stem: string, fw = FW): PortFile {
  const b = withTable(dkm(`port/${stem}`, { size: 400 }), 2, [], [nameHash('port'), V1_0]);
  headers.derive(b, b, { table: { fw } });
  return portFileOf(headers, stem, b, fileHashHex(b))!;
}

/** A hard need of the port file. */
export const PORT_NEED: [number, number, boolean][] = [[nameHash('port'), 0, true]];

export const depsOf = (services: ServiceFile[], over: Partial<ProviderDeps> = {}): ProviderDeps => ({
  mayReplace: async () => true,
  services,
  ports: [portFile('dt-1')],
  runtimeIdentity: (info) => ({ version: info.runtime, fingerprint: null, fw: info.fw_id }),
  runtimeServices: new Set(),
  ...over,
});
