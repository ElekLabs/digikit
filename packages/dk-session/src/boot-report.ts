import { BOOT_LEVEL } from './gen_host_dir.ts';
import { BOOT_ROWS } from './gen_proto.ts';

/** The resident core's boot record as reported by INFO. */
export interface DkBootReport {
  /** Sequence of the selection record used at boot (0 when missing). It can repeat across boots. */
  sequence: number;
  /** Boot counter at the start of this boot. */
  counter: number;
  /** `BOOT_LEVEL.SAFE_*` code. */
  reason: number;
  /** `BOOT_LEVEL.CORE_*` code. */
  coreCause: number;
  stable: boolean;
  selected: number;
  loaded: number;
  /** Signed result codes in selection order. */
  results: number[];
}

/** A selected module's boot result while its DSP part is still loading (`LOADING` in runtime/core/abi.toml; the final result replaces it). */
export const BOOT_RESULT_LOADING = 1;

/** Does a module of the boot selection still load its DSP part? Its final result is not in the report yet. */
export function bootLoading(boot: DkBootReport): boolean {
  return boot.results.some((r) => r === BOOT_RESULT_LOADING);
}

const DKB1 = 0x444b4231;
const HEADER_BYTES = 32;

export function parseBootReport(body: Uint8Array): DkBootReport | undefined {
  if (body.length < HEADER_BYTES) return;
  const view = new DataView(body.buffer, body.byteOffset, body.byteLength);
  if (view.getUint32(0) !== DKB1) return;
  const stable = view.getUint32(20);
  const selected = view.getUint32(24);
  if (stable > 1 || selected > BOOT_ROWS || body.length < HEADER_BYTES + 4 * selected) return;
  return {
    sequence: view.getUint32(4),
    counter: view.getUint32(8),
    reason: view.getUint32(12),
    coreCause: view.getUint32(16),
    stable: stable === 1,
    selected,
    loaded: view.getUint32(28),
    results: Array.from({ length: selected }, (_, index) => view.getInt32(HEADER_BYTES + 4 * index)),
  };
}

const safeReasons: Partial<Record<number, string>> = {
  [BOOT_LEVEL.SAFE_COUNTER]: 'two boots ended before the stable period',
  [BOOT_LEVEL.SAFE_KEY]: 'safe-mode key held at power-on',
  [BOOT_LEVEL.SAFE_FLAG]: 'one-time safe mode requested',
  [BOOT_LEVEL.SAFE_DSP]: 'DSP stopped during the previous run',
  [BOOT_LEVEL.SAFE_PANIC]: 'runtime panic during the previous run',
  [BOOT_LEVEL.SAFE_READ]: 'module selection unreadable',
};

const coreCauses: Partial<Record<number, string>> = {
  [BOOT_LEVEL.CORE_CRASHES]: 'repeated unstable boots, including in safe mode',
  [BOOT_LEVEL.CORE_MISSING]: 'system package missing',
  [BOOT_LEVEL.CORE_INCOMPATIBLE]: 'system package incompatible',
  [BOOT_LEVEL.CORE_DAMAGED]: 'system package damaged',
  [BOOT_LEVEL.CORE_UNREADABLE]: 'could not read the system package',
};

const packageCauses: readonly number[] = [
  BOOT_LEVEL.CORE_MISSING,
  BOOT_LEVEL.CORE_INCOMPATIBLE,
  BOOT_LEVEL.CORE_DAMAGED,
  BOOT_LEVEL.CORE_UNREADABLE,
];

/** A boot that is not a normal one: the one-line summary and whether the core runs without its system package (core-only because it was missing or refused). */
export interface SafeBoot {
  summary: string;
  packageFault: boolean;
}

/** The safe or core-only state of an INFO reply, or undefined for a normal boot. The one reading of the boot report; the boot monitor and the dev loop share it. */
export function describeSafeBoot(info: { safe_mode: boolean; boot?: DkBootReport }): SafeBoot | undefined {
  const boot = info.boot;
  if (boot?.reason === BOOT_LEVEL.SAFE_CORE_ONLY)
    return {
      summary: `Core only: ${coreCauses[boot.coreCause] ?? 'cause unavailable'}`,
      packageFault: packageCauses.includes(boot.coreCause),
    };
  if (info.safe_mode || (boot && boot.reason !== BOOT_LEVEL.SAFE_NONE))
    return {
      summary: `Safe mode: ${(boot && safeReasons[boot.reason]) ?? 'reason unavailable'}`,
      packageFault: false,
    };
}
