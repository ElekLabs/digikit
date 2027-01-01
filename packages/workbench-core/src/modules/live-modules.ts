// The live operations of the runtime (LOAD, UNLOAD, RELOAD) and what each outcome carries.
import { loadsName } from './loads-name.ts';
import { deviceRuntime } from './device-runtime.ts';
import { DkError, DkSession, E_CONTRACT, type RuntimeWords } from '@digi/dk-session';
import { LOAD_STATUS, STATUS } from '@digi/dk-session/gen_proto';
import { logMark, refusalWord } from './refusal-word.ts';
import type { Emit } from './transfer-types.ts';
import { requireRuntime } from '../card/apply.ts';
import { readBuiltRuntime } from '../card/read.ts';

/** The live operations of the runtime's one job (`LOAD`, `UNLOAD`, `RELOAD`). */
export type LiveOp = 'load' | 'unload' | 'reload';

/**
 * A live change of the modules at `paths` (card paths whose files are on the card already; for an unload the file only names the module): no boot. Each change is one job, one after
 * another. The caller tells three outcomes apart, each with a numeric result:
 * - `done`: the change is made (a load: loaded; an unload: not loaded any more; a reload: the new file is loaded).
 * - `refused`: refused before anything changed (an unload or a reload of a module that is not loaded, a load of one that is, an upload is open, the transport plays, the module built
 *   menus, an effect is on a route, a key was dropped, a plan or load check failed, a runtime without the operation): the module is as it was.
 * - `failed`: failed after the old module was torn down (a reload: the load of the new file, its DSP part, or the teardown; a load never tears anything down): the module is not
 *   loaded, as after a plain unload.
 * Neither list is thrown: the caller recovers (select and restart) or reports. A link error rejects. The events are `<op>`, `<op>-refused`, `<op>-failed` and `done`.
 */
export async function liveModules(
  s: DkSession,
  op: LiveOp,
  paths: string[],
  emit: Emit = () => {},
  opts: { withinMs?: number } = {},
): Promise<{ done: string[]; refused: ReloadOutcome[]; failed: ReloadOutcome[] }> {
  const info = await s.info();
  requireRuntime(info);
  const done: string[] = [];
  const refused: ReloadOutcome[] = [];
  const failed: ReloadOutcome[] = [];
  const run = op === 'load' ? s.loadAndWait : op === 'unload' ? s.unloadAndWait : s.reloadAndWait;
  for (const path of paths) {
    emit({ event: op, path });
    const mark = await logMark(s);
    try {
      const { result, unloaded } = await run.call(s, path, opts);
      if (result === 0) done.push(path);
      else if (unloaded) {
        const needs = await reportedNeeds(s, path);
        const refusal = await refusalWord(s, path, mark);
        failed.push({ path, result, ...(needs ? { needs } : {}), ...(refusal !== undefined ? { refusal } : {}) });
        emit({ event: `${op}-failed`, path, result });
      } else {
        const { version } = deviceRuntime(info);
        const words = result === E_CONTRACT && version !== null ? await contractWords(s, path, version) : undefined;
        const needs = await reportedNeeds(s, path);
        const refusal = await refusalWord(s, path, mark);
        refused.push({
          path,
          result,
          ...(words ? { words } : {}),
          ...(needs ? { needs } : {}),
          ...(refusal !== undefined ? { refusal } : {}),
        });
        emit({ event: `${op}-refused`, path, result });
      }
    } catch (e) {
      const code = e instanceof DkError && e.status !== undefined ? STATUS_CODE.get(e.status) : undefined;
      if (code === undefined || !REFUSED_AT_QUEUE.has(e instanceof DkError ? (e.status ?? '') : '')) throw e;
      refused.push({ path, result: code });
      emit({ event: `${op}-refused`, path, result: code });
    }
  }
  emit(
    op === 'reload' ? { event: 'done', reloaded: done, refused, failed } : { event: 'done', op, done, refused, failed },
  );
  return { done, refused, failed };
}

/** RELOAD of the modules loaded from `paths` (`liveModules`): `reloaded` is its `done`. */
export async function reloadModules(
  s: DkSession,
  paths: string[],
  emit: Emit = () => {},
  opts: { withinMs?: number } = {},
): Promise<{ reloaded: string[]; refused: ReloadOutcome[]; failed: ReloadOutcome[] }> {
  const { done, refused, failed } = await liveModules(s, 'reload', paths, emit, opts);
  return { reloaded: done, refused, failed };
}

/** A path and the status a reload ended with (a number: the runtime's `E_*` code). */
export interface ReloadOutcome {
  path: string;
  result: number;
  /** E_CONTRACT only: the runtime word of the file and of the device, for the refusal text. */
  words?: RuntimeWords;
  /** E_IMPORT only: the platform module the runtime reports as missing from the image (without the `core/` prefix), when it reported one. */
  needs?: string;
  /** The refusal detail word of the runtime's log (`refusalDetail`: rule, package, argument), when the debug module logged one. */
  refusal?: number;
}

/** The module the runtime reports its imports need that is not in the image, for the module at `path`; none when it reported nothing or cannot be asked. */
async function reportedNeeds(s: DkSession, path: string): Promise<string | undefined> {
  try {
    return (await s.loadStates()).find((m) => loadsName(m.name) === loadsName(path))?.needs;
  } catch {
    return undefined;
  }
}

/** The words of an E_CONTRACT refusal of the file at `path`; none when the header cannot be read. */
async function contractWords(s: DkSession, path: string, device: number): Promise<RuntimeWords | undefined> {
  try {
    const built = await readBuiltRuntime(s, path);
    return built === undefined ? undefined : { built, device };
  } catch {
    return undefined;
  }
}

/** The statuses of a RELOAD, LOAD or UNLOAD request that mean "not now or not this way": nothing changed and the old module runs. */
const REFUSED_AT_QUEUE = new Set<string>([
  'E_NOT_FOUND',
  'E_LOADED',
  'E_BUSY',
  'E_STATE',
  'E_PROTO',
  'E_FORMAT',
  'E_MSG',
  'E_RELOAD_RETAINED',
]);

const STATUS_CODE = new Map<string, number>([...STATUS, ...LOAD_STATUS].map(([code, name]) => [name, code]));
