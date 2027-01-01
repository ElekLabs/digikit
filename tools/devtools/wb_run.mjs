// `wb run`: build and pack one module for the connected device, install it with the services it needs, select it, restart, check that it loaded
// and show the log. `mise run dk:run` runs it.
//
//     wb (--port SUB | --emu [--run-dir DIR]) run AUTHOR/NAME [--only] [--no-restart] [--force] [--seconds N] [--out FILE]
//
// The module and digikit/debug (the log exists only while it is loaded) are added to the boot selection; `--only` replaces the selection with
// the two. The install, the fit rule, the selection, the restart and the log follow are the ones of the workbench and `wb log follow`; this file
// orders them and says how a run ended: loaded (exit 0), refused with the runtime's reason, safe mode, or no boot (exit 1). `--no-restart` stops
// after the selection (exit 0). The module is packed into a folder of this run, never into out/modules, which every checkout shares.
import { mayReplaceFiles } from '../../packages/workbench-core/src/firmware/update-record.ts';
import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { DEBUG_MODULE, PollTimeout, describeSafeBoot, hasCap, poll } from '../../packages/dk-session/src/index.ts';
import { errorText } from '../../packages/error-text/src/index.ts';
import { requireRuntime } from '../../packages/workbench-core/src/card/apply.ts';
import { DkNeeds } from '../../packages/workbench-core/src/modules/dkneeds.ts';
import { fitsNow, setFitReader } from '../../packages/workbench-core/src/modules/fit.ts';
import { hostInstallDeps, loadHostLibrary } from '../../packages/workbench-core/src/modules/host-library.ts';
import { install } from '../../packages/workbench-core/src/modules/install.ts';
import { refusedText } from '../../packages/workbench-core/src/modules/install-plan.ts';
import { conflictText, planMigration } from '../../packages/workbench-core/src/card/placement.ts';
import { restartDevice } from '../../packages/workbench-core/src/modules/restart-device.ts';
import { createNodeHost } from '../../packages/workbench-core/src/node/node-host.ts';
import { currentSelection, mergeSelection } from '../../packages/workbench-core/src/transfer/boot-selection.ts';
import { liveReason } from '../../packages/workbench-core/src/transfer/live-ops.ts';
import { eventText, notInstalled } from '../../packages/workbench-core/src/transfer/transfer-core.ts';
import { defaultLogFile, onInterrupt } from './wb_log_commands.mjs';
import { follow as followLog } from './wb_log_follow.mjs';
import { targetError } from './wb_target.mjs';

const USAGE =
  'usage: wb (--port SUB | --emu [--run-dir DIR]) run AUTHOR/NAME [--only] [--no-restart] [--force] [--seconds N] [--out FILE]';

/** The modules a safe boot reports in LOADS: those of the selection record's head, not of its tail file (runtime/core/src/rs/src/boot.rs). */
const SAFE_BOOT_NAMES = 8;

/** A boot becomes stable about 30 s after its start; a device that is not stable after this long will not become so by waiting. */
const STABLE_WITHIN_MS = 60_000;

/**
 * Wait until the running boot counts as good. The runtime counts a boot that ends earlier as failed, and two of those give a safe boot. A safe
 * boot is not waited for (a restart ends it), nor is a runtime that does not report it. A boot that stays unstable is restarted all the same.
 */
export async function waitUntilStable(session, log) {
  const waiting = (info) => !!info.boot && !info.boot.stable && !describeSafeBoot(info);
  if (!waiting(await session.info())) return;
  log(
    'waiting until the last start counts as good (up to 30 s after it), so that this restart is not counted as a failed start',
  );
  try {
    await poll(
      session.clock,
      () => session.info(),
      (info) => !waiting(info),
      {
        withinMs: STABLE_WITHIN_MS,
        intervalMs: 1000,
        message: 'the running boot did not become stable',
      },
    );
  } catch (e) {
    if (!(e instanceof PollTimeout)) throw e;
    log('the running start did not count as good in time: restarting anyway');
  }
}

/** The selection of the next boot: the one of before at the paths its files have now (`moved`: [from, to] pairs), then `add`. */
export function bootSelection({ before, moved, add }) {
  const to = new Map(moved);
  return mergeSelection(
    before.map((p) => to.get(p) ?? p),
    add,
  );
}

/** How the boot ended for the module at `file` (its card path), from INFO and LOADS. A safe boot loads nothing, whatever LOADS says. */
export function bootOutcome(info, loads, file) {
  const safe = describeSafeBoot(info);
  if (safe) return { end: 'safe', reason: safe.summary };
  // LOADS names a selected module by the first 27 characters of its file name
  const name = file.slice(file.lastIndexOf('/') + 1).slice(0, 27);
  const state = loads.find((m) => m.name === name);
  if (!state) return { end: 'refused', reason: 'Not in the boot selection.' };
  if (state.result >= 0) return { end: 'loaded' };
  return {
    end: 'refused',
    reason: liveReason(state.result, undefined, state.needs ? [`core/${state.needs}`] : []),
  };
}

/** Why the module will not load into the empty runtime of the next boot, or undefined. Without `pools` there is no verdict on the limits. */
function fitRefusal(module, pools) {
  if (!module.needs) return 'the file is not one the loader accepts';
  return pools ? fitsNow(module.needs, pools, true)?.describe : undefined;
}

/**
 * What is on the device after a run that stopped at `stage`, and the way back. `target` is the target words of the command line, `before` the
 * selection of before (empty when it was not read).
 */
export function deviceState(stage, { target, file, selection, before }) {
  const was = before.length ? `The selection before was: ${before.join(', ')}.` : '';
  const safeBoot =
    'To start without modules, hold RECORD at power-on; then untick the module in SETTINGS > DIGIKIT > MODULES and restart.';
  const cards = 'Files that were moved, replaced or installed are listed above; older builds of them are not kept.';
  const remove = `To remove the file: untick the module in SETTINGS > DIGIKIT > MODULES, restart, then mise run dk:store -- ${target} rm ${file}`;
  const text = {
    untouched: ['Nothing on the device changed.'],
    installing: [
      'The device still runs the same modules, and this run added nothing to the boot selection. Files of this run may be on the card (each',
      'one whole); the next boot loads the new build of a file that was already selected.',
      cards,
      remove,
    ],
    selected: [
      `The files are on the card and the next boot loads: ${selection.join(', ')}. The device still runs the old boot.`,
      was,
      'Restart it to load them, or change the selection in SETTINGS > DIGIKIT > MODULES.',
    ],
    restarted: [
      `The files are on the card and the boot selection is: ${selection.join(', ')}.`,
      was,
      'Power-cycle the device.',
      safeBoot,
    ],
    booted: [`${file} is on the card and selected.`, was, cards, safeBoot, remove],
    safe: [
      `${file} is on the card and selected; the selection is kept and nothing runs until a restart. Restart it once: two starts that end within`,
      '30 s give a safe boot too. If it comes up safe again, untick the module in SETTINGS > DIGIKIT > MODULES.',
      was,
      remove,
    ],
    debugMissing: [
      `${file} is on the card, but this run added nothing to the boot selection, and the log needs ${DEBUG_MODULE}.`,
      cards,
      remove,
    ],
  }[stage];
  return text.filter(Boolean).join('\n');
}

/**
 * One run over `session`. `prepare(device)` builds and packs: it gives `module` and `debug` (library modules), `planMoves(want)` (from reads alone, what an
 * install does to the module files: `conflicts`, `moved` as [from, to] pairs, and the `selection` when it has to be written again) and `install(id)`. `follow(seconds)` shows the log of the new boot. `logCheck` is told of the restart
 * (wb_log.mjs). Returns how the run ended; every end but `loaded` and `selected` has printed why and what is on the device.
 */
export async function runModule(
  { session, prepare, follow, logCheck, emit, log, error },
  { target, only = false, restart = true, force = false, seconds = 10, limits = {} },
) {
  let stage = 'untouched';
  const state = { target, file: '', selection: [], before: [] };
  const stop = (end, reason) => {
    error(`error: ${reason}`);
    error(deviceState(stage, state));
    return { end, reason };
  };
  try {
    const info = await session.info();
    requireRuntime(info);
    const { module, debug, planMoves, install: installId } = await prepare(info.port);
    state.file = module.path;
    const pools = hasCap(info, 'POOLS') ? await session.capacity().catch(() => null) : null;
    const why = fitRefusal(module, pools);
    if (why && !force)
      return stop('refused', `${module.id} will not fit this device: ${why} (--force installs it anyway)`);
    if (why) log(`WARNING ${module.id} will not fit this device: ${why}; installing anyway (--force)`);
    // from reads alone: two different files of one module stop the run before anything is written
    const moves = await planMoves(
      new Map([
        [module.id, module.path],
        [debug.id, debug.path],
      ]),
    );
    if (moves.conflicts.length) return stop('refused', conflictText(moves.conflicts));
    // read before anything changes: a selection that cannot be read exactly must not be replaced by a part of it. The plan has it when a
    // selected file moves, or has moved since the last boot, whose names LOADS gives.
    try {
      state.before = moves.selection ?? (await currentSelection(session));
    } catch (e) {
      if (!only)
        return stop(
          'failed',
          `${errorText(e)} (--only selects just ${module.id} and ${DEBUG_MODULE} and drops the rest)`,
        );
      log(`the selection before could not be read: ${errorText(e)}`);
    }
    if (!only && describeSafeBoot(info) && state.before.length >= SAFE_BOOT_NAMES)
      return stop(
        'failed',
        `the device is in safe mode and reports only the first ${SAFE_BOOT_NAMES} selected modules: restart it normally first, so that the rest of the selection is not lost (--only selects just ${module.id} and ${DEBUG_MODULE})`,
      );
    const add = [debug.path, module.path];
    state.selection = bootSelection({ before: only ? [] : state.before, moved: moves.moved, add });
    stage = 'installing';
    // the install moves the files. The module first: when it is refused, nothing on the card has changed
    for (const id of new Set([module.id, debug.id])) {
      const result = await installId(id);
      if (notInstalled(result).length) {
        const { refused, conflicts } = result;
        stage = id === module.id ? 'untouched' : 'debugMissing';
        const reason = refused?.length ? refusedText(refused[0]) : 'could not be installed';
        return stop('refused', conflicts?.length ? conflictText(conflicts) : `${id} ${reason}`);
      }
    }
    await session.select(state.selection);
    stage = 'selected';
    if (state.before.length) log(`the selection before: ${state.before.join(', ')}`);
    log(`selected ${state.selection.join(', ')} (what the next boot loads)`);
    if (!restart) {
      log('not restarted: it loads at the next restart');
      return { end: 'selected' };
    }
    await waitUntilStable(session, log);
    await logCheck.restarting();
    try {
      await restartDevice(
        session,
        (e) => {
          if (e.event === 'wait') stage = 'restarted'; // the device took the RESTART
          emit(e);
        },
        limits,
      );
    } catch (e) {
      const came = stage === 'restarted';
      return stop(came ? 'no-boot' : 'failed', `${came ? 'the device did not come back: ' : ''}${errorText(e)}`);
    }
    stage = 'booted';
    await logCheck.restarted();
    const outcome = bootOutcome(await session.info(), await session.loadStates(), module.path);
    if (outcome.end === 'safe') {
      stage = 'safe';
      return stop('safe', `the device came up in safe mode, no module loaded: ${outcome.reason}`);
    }
    if (outcome.end === 'refused') return stop('refused', `${module.id} did not load: ${outcome.reason}`);
    log(`loaded ${module.id}`);
    if (seconds > 0) {
      try {
        await follow(seconds);
      } catch (e) {
        // the module is in: nothing to undo, only the log is missing
        const reason = `${module.id} loaded, but its log could not be followed: ${errorText(e)}`;
        error(`error: ${reason}`);
        return { end: 'failed', reason };
      }
    }
    return outcome;
  } catch (e) {
    return stop('failed', errorText(e));
  }
}

/** `prepare` of `runModule` on this checkout: `pack(id, device, file)` runs patchkit; the files go to a folder of this run that is removed again. */
export function hostPrepare({ root, id, pack, session, emit }) {
  return async (device) => {
    const needs = await DkNeeds.create(new Uint8Array(await createNodeHost({ root }).firmware.patchkitWasm()));
    setFitReader(needs);
    const dir = mkdtempSync(path.join(tmpdir(), 'wb-run-'));
    let library;
    try {
      mkdirSync(path.join(dir, device));
      for (const [n, one] of [...new Set([id, DEBUG_MODULE])].entries())
        await pack(one, device, path.join(dir, device, `${n}.dkm`));
      library = await loadHostLibrary(createNodeHost({ root, libraryDir: dir }).library, device, needs);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
    const named = (one) => {
      const found = library.modules.find((m) => m.id === one);
      if (!found) throw new Error(`the pack of ${one} for ${device} gave no module of that id`);
      return found;
    };
    const deps = { ...hostInstallDeps(library, needs), mayReplace: mayReplaceFiles(session) };
    return {
      module: named(id),
      debug: named(DEBUG_MODULE),
      async planMoves(want) {
        const info = await session.info();
        const plan = await planMigration(session, needs, info, emit, want);
        const conflicts = plan.conflicts.filter((c) => want.has(c.id));
        return { conflicts, moved: plan.moves.map((m) => [m.from, m.to]), selection: plan.selection?.paths };
      },
      install: (one) => install(session, needs, [one], library.modules, emit, deps),
    };
  };
}

/**
 * One `wb run` command. A command without one target, or with wrong words, fails before anything is opened or built. `withLink` opens the target
 * and runs its argument on the link. `setStatus(1)` reports a failure; success reports nothing, so it cannot hide what the log check found.
 */
export async function runCommand({
  rest,
  opts,
  portGiven,
  root,
  withLink,
  pack,
  fail,
  setStatus,
  log = console.log,
  error = console.error,
  interrupt = onInterrupt,
}) {
  const refused = targetError('run commands', opts, portGiven);
  if (refused) fail(refused);
  const [id] = rest;
  if (rest.length !== 1 || !/^[^/\s]+\/[^/\s]+$/.test(id)) fail(USAGE);
  const seconds = opts.seconds === undefined ? 10 : Number(opts.seconds);
  if (!(seconds >= 0)) fail(`--seconds: not a number of seconds: "${opts.seconds}"`);
  const target = opts.emu ? `--emu${opts['run-dir'] ? ` --run-dir ${opts['run-dir']}` : ''}` : `--port ${opts.port}`;
  await withLink(async (link) => {
    const { session, logCheck } = link;
    // the Transfer pane's progress lines, without the upload steps and its "select it on the device" end of an install
    const emit = (e) => {
      if (e.event !== 'progress' && !(e.event === 'done' && !e.restarted)) log(eventText(e));
    };
    const follow = async (forSeconds) => {
      const stop = interrupt();
      try {
        await followLog(
          session,
          { out: opts.out ?? defaultLogFile(root), intervalMs: 1000, once: false, from: 0, seconds: forSeconds },
          {
            // the log check of the command keeps the saved position of the target
            memory: { load: async () => undefined, save: async () => {} },
            signal: stop.signal,
            emulated: !!opts.emu,
            setStatus,
            log,
            error,
            shown: (seq) => logCheck.printed(seq),
          },
        );
      } finally {
        stop.dispose();
      }
    };
    const { end } = await runModule(
      { session, prepare: hostPrepare({ root, id, pack, session, emit }), follow, logCheck, emit, log, error },
      {
        target,
        only: !!opts.only,
        restart: !opts['no-restart'],
        force: !!opts.force,
        seconds,
        // an emulator on a busy host boots slowly in real time
        limits: opts.emu ? { bootTimeoutMs: 600_000, loadedTimeoutMs: 120_000 } : {},
      },
    );
    if (end !== 'loaded' && end !== 'selected') setStatus(1);
  });
}
