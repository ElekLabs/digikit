// The LOADS reply in words: the state of each module of the boot selection and why a module is not active (docs/plans/runtime-and-services.md section 8,
// item R11). The numbers are `[load.state]` and `[load.status]` of sdk/sdk.toml (gen_proto.ts). Written without TS-only runtime syntax so node can import it.
import { contractRefusal, E_CONTRACT, type RuntimeWords } from './runtime-refusal.ts';
import { LOAD_STATE, LOAD_STATUS } from './gen_proto.ts';

export type ModuleStateName =
  'SELECTED' | 'PLANNED' | 'REFUSED' | 'INIT' | 'DSP_LOADING' | 'ACTIVE' | 'FAILED' | 'SKIPPED' | 'UNLOADED';

/** A module of the last boot's selection as the runtime's LOADS record has it. */
export interface ModuleState {
  /** Position in the selection. */
  index: number;
  /** The file name the runtime kept (`usb-fast.dkm`, 27 characters at most). */
  name: string;
  state: ModuleStateName;
  /** OK (0), LOADING (1) or the negative load code that says why. */
  result: number;
  /** What the boot plan refused on (version 2; zeros for a version 1 reply): by code, E_PLAN_KIND the name hash of the service and the local kind, E_MISSING the name hash of the service,
   * E_PLAN_KEY the service and the key, E_PLAN_FIT the name hash of the service and of the pool that is short (the owner of a service pool, the holder of a hook site or slot), or, with
   * a second word of 0, the capacity kind of the device rule. */
  detail: [number, number];
  /** E_IMPORT only: the module its imports need that is not in the image, without the `core/` prefix (usb-bulk). */
  needs?: string;
}

const E_IMPORT = -7;
const E_SAFE_MODE = -44;
const E_MISSING = -73;
const E_PLAN_KIND = -75;
const E_PLAN_OWNER = -76;
const E_PLAN_KEY = -77;
const E_PLAN_FIT = -78;
const E_RELOAD_RETAINED = -87;
const PLAN_CODES: number[] = [E_PLAN_KIND, E_PLAN_OWNER, E_PLAN_KEY, E_PLAN_FIT];

/** Bytes of one module in a version 1 reply (result, needs, name) and in a version 2 reply (result, state, 3 zero bytes, detail, needs, name). */
const ENTRY_V1 = 44;
const ENTRY_V2 = 56;

/** The state a version 1 reply implies: it carried no state, so it follows from the result code (the plan's codes are a refusal; E_CONTRACT and E_MISSING
 * cannot be told apart from a loader failure and count as failures). */
function impliedState(result: number): ModuleStateName {
  if (result === 0) return 'ACTIVE';
  if (result === 1) return 'DSP_LOADING';
  if (result === E_SAFE_MODE) return 'SKIPPED';
  return PLAN_CODES.includes(result) ? 'REFUSED' : 'FAILED';
}

/** Read the body of a LOADS reply (version 1 or 2). */
export function parseLoads(b: Uint8Array): ModuleState[] {
  const version = b[0];
  if (version !== 1 && version !== 2) throw new Error(`LOADS: unknown version ${version}`);
  const entry = version === 2 ? ENTRY_V2 : ENTRY_V1;
  const n = b[1]!;
  if (b.length < 2 + entry * n) throw new Error('LOADS: short reply');
  return readEntries(b, 2, n, 0, version === 2);
}

/** The head of a version 3 reply: `u8 version, u8 total, u8 start, u8 n`. */
const PAGED_HEAD = 4;

/** Read the body of a version 3 LOADS reply (capability PAGED_LISTS): the modules of this page, numbered from its `start`, and how many the selection has. */
export function parseLoadsPage(b: Uint8Array): { total: number; start: number; states: ModuleState[] } {
  if (b[0] !== 3) throw new Error(`LOADS: unknown version ${b[0]}`);
  const [total, start, n] = [b[1]!, b[2]!, b[3]!];
  if (b.length < PAGED_HEAD + ENTRY_V2 * n) throw new Error('LOADS: short reply');
  return { total, start, states: readEntries(b, PAGED_HEAD, n, start, true) };
}

/** `n` entries from byte `from`, selection index `first` on; the version 2 layout has the state and the detail words, version 1 neither. */
function readEntries(b: Uint8Array, from: number, n: number, first: number, v2: boolean): ModuleState[] {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const entry = v2 ? ENTRY_V2 : ENTRY_V1;
  const str = (at: number, len: number) => {
    let out = '';
    for (let i = 0; i < len && b[at + i]; i++) out += String.fromCharCode(b[at + i]!);
    return out;
  };
  const out: ModuleState[] = [];
  for (let i = 0; i < n; i++) {
    const at = from + entry * i;
    const result = v.getInt32(at);
    let state: ModuleStateName;
    let detail: [number, number] = [0, 0];
    let rest = at + 8;
    if (v2) {
      const named = LOAD_STATE.find(([code]) => code === b[at + 4])?.[1] as ModuleStateName | undefined;
      if (!named) throw new Error(`LOADS: unknown state ${b[at + 4]}`);
      state = named;
      detail = [v.getUint32(at + 8), v.getUint32(at + 12)];
      rest = at + 16;
    } else {
      state = impliedState(result);
      rest = at + 4;
    }
    const needs = str(rest, 12);
    out.push({ index: first + i, name: str(rest + 12, 28), state, result, detail, ...(needs ? { needs } : {}) });
  }
  return out;
}

/** The module name without its `.dkm`: `usb-fast.dkm` is `usb-fast`. */
export const stateModule = (m: Pick<ModuleState, 'name'>): string => m.name.replace(/\.dkm$/, '');

/** What a host calls the pool (owner hash, name hash): its title from the catalogue; undefined for a hash it does not know. */
export type PoolName = (owner: number, name: number) => string | undefined;

const hex = (n: number): string => `0x${n.toString(16)}`;

/** Why a module is not active, in words about the module; undefined for ACTIVE. The one place of these texts: Transfer shows it, the menu's short forms follow it. */
export function moduleReason(
  m: ModuleState,
  words?: RuntimeWords,
  poolName?: PoolName,
  /** Who holds the pool (owner hash, name hash), in a sentence; undefined when it is not known. */
  heldBy?: PoolName,
): string | undefined {
  if (m.state === 'ACTIVE') return undefined;
  if (m.state === 'DSP_LOADING') return 'its DSP part is still loading';
  if (m.state === 'SELECTED' || m.state === 'PLANNED' || m.state === 'INIT') return 'loading has not finished';
  if (m.state === 'SKIPPED') return 'this boot is in safe mode, so no module is loaded';
  if (m.state === 'UNLOADED') return 'it was unloaded while the device was running; its file is still on the card';
  if (m.state === 'REFUSED') {
    if (m.result === E_PLAN_FIT) {
      const named = poolName?.(m.detail[0], m.detail[1]);
      const what = named ?? `pool ${hex(m.detail[1])} of ${hex(m.detail[0])}`;
      const holders = heldBy?.(m.detail[0], m.detail[1]);
      return `no room: ${what} is full${holders ? `. ${holders}` : ' (what is short is held by its owner)'}`;
    }
    if (m.result === E_PLAN_KIND)
      return `its records of kind ${m.detail[1]} of the service ${hex(m.detail[0])} have no owner: no loaded service takes that kind`;
    if (m.result === E_PLAN_OWNER) return `another service already owns ${hex(m.detail[0])}`;
    if (m.result === E_PLAN_KEY)
      return `another selected module has the same key ${hex(m.detail[1])} for a kind of the service ${hex(m.detail[0])}`;
    // a pool name in the second word: the module claims a resource that no service of the boot declares
    if (m.result === E_MISSING && m.detail[1]) {
      const what = poolName?.(m.detail[0], m.detail[1]) ?? `pool ${hex(m.detail[1])} of ${hex(m.detail[0])}`;
      return `it uses ${what}, which no service it needs offers`;
    }
    if (m.result === E_MISSING)
      return m.detail[0]
        ? `the service ${hex(m.detail[0])} that it needs is not provided by the runtime, and no provider file for it loaded`
        : 'a service it needs is not provided by the runtime or by an earlier selected module';
    if (m.result === E_CONTRACT) return contractRefusal(words);
  }
  if (m.result === E_IMPORT && m.needs)
    return `this firmware has no core/${m.needs}. Flash firmware from the Firmware page.`;
  return LOAD_STATUS.find(([code]) => code === m.result)?.[2] ?? `error ${m.result}`;
}

/**
 * What a load result code of the boot report says, for a module not known by name (the boot report holds the codes alone): the contract refusal in words
 * (a stale module built for another runtime), the status table's text for the others, a negative code only.
 */
export function loadResultText(code: number): string {
  if (code === E_CONTRACT)
    return 'built for another runtime version: repack the module with the runtime of the device and install it again';
  return LOAD_STATUS.find(([c]) => c === code)?.[2] ?? `error ${code}`;
}

/** Whether the runtime holds the module until the device restarts: it could not release it. */
export function needsRestart(m: ModuleState): boolean {
  return m.result === E_RELOAD_RETAINED;
}

/** One line for the Transfer list and the log: `pluck refused: no room: ...`, `usb-fast not loaded: ...`. Undefined for a module that is active or loading. */
export function moduleStateText(
  m: ModuleState,
  words?: RuntimeWords,
  poolName?: PoolName,
  heldBy?: PoolName,
): string | undefined {
  const why = moduleReason(m, words, poolName, heldBy);
  if (why === undefined || m.state === 'DSP_LOADING') return undefined;
  if (needsRestart(m)) return `${stateModule(m)}: ${why}`;
  const lead = m.state === 'REFUSED' ? 'refused' : m.state === 'SKIPPED' ? 'skipped' : 'not loaded';
  return `${stateModule(m)} ${lead}: ${why}`;
}
