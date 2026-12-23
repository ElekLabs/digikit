// The emulator of the open workspace: Start, Revert, Reload, Cold Boot, Rebuild Modules and the file watcher's reload, the firmware commands, the
// Runtime and DSP ticks and Set Up Emulator. A command that needs the emulator section is hidden from a workspace without one (an empty or hardware-only workspace), and
// the ones the Workspace menu offers only for the emulator target are hidden while a device is the target. Where a boot may be interrupted
// (Change Firmware and the other commands that take a new firmware) the queue's admission says so (`admission.ts`).
import { isEmpty } from '@digi/workbench-core/host/workspace.ts';
import { ask, cancelled, makePlan, wait, type Outcome, type Step } from '../plan';
import { fileName, rebootStep, startSteps } from './boot';
import { persistStep } from './persist-step';
import { replaceWithFirmware } from './create';
import type { LeaveRead } from './leave';
import type { RulesOf } from './rule';
import { hasEmulator, onEmulator, shown, type Where } from './targets';

const REVERT = 'Revert to the checkpoint? Card changes are lost.';

const mounted = ({ facts }: Where) => facts.card === 'mounted';
/** A card is mounted or booting: Start and Set Up are hidden then, not greyed. */
const hasCard = ({ facts }: Where) => facts.card !== 'off';
/** The firmware the document pins. */
const pinned = ({ doc }: Where) => doc.doc.emulator?.firmware.path ?? '';

/** Start again on the firmware the user picked: the card is mounted on it, and a boot that runs is replaced. */
function locate(read: LeaveRead): Outcome {
  const where = pinned(read);
  if (read.answers.firmware === undefined) return ask({ ask: 'firmware', start: where || null });
  if (read.answers.firmware === null) return cancelled();
  return makePlan('Starting emulator', startSteps(where, read.answers.firmware));
}

/** The running card loads again from the document, after `edit` (the Runtime and DSP ticks). */
const restart = (where: Where, edit: Step, why: string): Outcome =>
  makePlan('Restarting emulator', [edit, { kind: 'preserve' }, rebootStep(pinned(where), 'reload', why)]);

const NOT_RUNNING = 'The emulator is not running.';
const STARTING = 'The emulator is starting.';
const STOP = 'Stop the emulator? Card changes since the last checkpoint are lost.';
const FIXED_BUILD = 'This workspace uses a fixed firmware build. Close it to rebuild modules.';

/** Why a command that needs a running emulator cannot run: it is still starting, or nothing runs. */
const notRunning = ({ facts }: Where) => (facts.targets.emulator.lifecycle === 'starting' ? STARTING : NOT_RUNNING);

// The run controls show while the emulator is the target, whatever the workspace holds. Reload and Cold Boot need a firmware file and no emulator that runs:
// an emulator that does not run is started from the document (mount and boot, cold for a Cold Boot), one that runs loads again (preserve, then the
// load from the document). Rebuild Modules needs an emulator that runs.
const reload: RulesOf<'reload'>['reload'] = {
  admission: 'emulator',
  applies: onEmulator,
  plan(ctx) {
    const { facts, command } = ctx;
    if (!facts.firmware.source) return wait('No firmware file is chosen.');
    if (facts.targets.emulator.lifecycle === 'starting') return wait(STARTING);
    const how = command.cold ? 'cold' : 'reload';
    const why = command.why ?? (command.cold ? 'Cold boot at' : 'Reloaded at');
    if (facts.emulatorLoaded) {
      // a Cold Boot restarts a workspace's card; an emulator no workspace owns (the launcher loaded it) only reloads its file
      if (command.cold && !mounted(ctx)) return wait('This emulator has no workspace card to cold boot.');
      return makePlan('Reloading emulator', [
        { kind: 'preserve' },
        rebootStep(pinned(ctx) || fileName(facts.appFirmware ?? ''), how, why),
      ]);
    }
    if (!hasEmulator(ctx)) return wait('This workspace has no emulator to start.');
    // nothing runs: a card the target still holds is let go (its own state kept) and the document's card starts again
    const start = startSteps(pinned(ctx), undefined, { why, cold: !!command.cold });
    return makePlan(
      command.cold ? 'Cold booting emulator' : 'Starting emulator',
      mounted(ctx) ? [{ kind: 'preserve' }, { kind: 'stop' }, ...start] : start,
    );
  },
};

const rebuildModules: RulesOf<'rebuildModules'>['rebuildModules'] = {
  admission: 'emulator',
  applies: onEmulator,
  plan(ctx) {
    if (!ctx.facts.emulatorLoaded) return wait(notRunning(ctx));
    // a saved workspace pins its build: a rebuild would run on an image the document does not name
    if (mounted(ctx) && !ctx.doc.slot) return wait(FIXED_BUILD);
    return makePlan('Reloading modules', [{ kind: 'rebuild', text: 'Reloading modules…' }]);
  },
};

// The firmware file changed: the unsaved workspace follows it (it takes the file as it is now), a saved one pins its build and does nothing.
const sourceChanged: RulesOf<'sourceChanged'>['sourceChanged'] = {
  admission: 'event',
  applies: (where) => onEmulator(where) && mounted(where) && where.doc.slot && where.facts.firmware.watching,
  plan: (ctx) =>
    makePlan('Reloading emulator', [
      { kind: 'preserve' },
      { kind: 'refollow' },
      rebootStep(pinned(ctx), 'reload', 'Reloaded after a change at'),
    ]),
};

export const emulatorRules = {
  start: {
    admission: 'user',
    applies: (where) => shown(where) && !hasCard(where),
    plan: (ctx) => makePlan('Starting emulator', startSteps(pinned(ctx))),
  },
  // the saved workspace takes the current build: the pin goes and the start runs again (after a refused start)
  useCurrentFirmware: {
    admission: 'user',
    applies: (where) => hasEmulator(where) && !mounted(where),
    plan: (ctx) =>
      makePlan('Starting emulator', [{ kind: 'edit', edit: { edit: 'withoutImagePin' } }, ...startSteps(pinned(ctx))]),
  },
  locateFirmware: {
    admission: 'interrupt',
    applies: (where) => hasEmulator(where) && !mounted(where),
    plan: locate,
  },
  // no card: the document's card on the new file; a running card: a new unsaved workspace (the saved one is not swapped)
  changeFirmware: {
    admission: 'interrupt',
    applies: shown,
    plan(ctx) {
      if (!mounted(ctx)) return locate(ctx);
      if (ctx.answers.firmware === undefined) return ask({ ask: 'firmware', start: ctx.facts.appFirmware });
      if (ctx.answers.firmware === null) return cancelled();
      return replaceWithFirmware(ctx, 'replace', { path: ctx.answers.firmware });
    },
  },
  // the Target menu's Stop Emulator: the card is let go as a leave lets it go, and a boot that runs is cancelled. A card with changes since its
  // last checkpoint is lost with it, so a mounted card is asked about first (a boot has no card to lose yet).
  stopEmulator: {
    admission: 'release',
    applies: hasEmulator,
    plan(ctx) {
      const { facts, answers } = ctx;
      // the emulator's own state, not the card's: a loaded emulator with no card (the launcher's) and a card whose boot failed can both be stopped
      const { active, lifecycle } = facts.targets.emulator;
      if (!active && lifecycle === 'stopped') return wait(NOT_RUNNING);
      if (mounted(ctx)) {
        if (answers.cardChange === undefined) return ask({ ask: 'cardChange' });
        if (answers.cardChange !== null) {
          if (answers.confirm === undefined) return ask({ ask: 'confirm', message: STOP, action: 'Stop Emulator' });
          if (!answers.confirm) return cancelled();
        }
      }
      return makePlan('Stopping emulator', [{ kind: 'stop', text: 'Stopping emulator…' }]);
    },
  },
  revert: {
    admission: 'user',
    applies: (where) => shown(where) && mounted(where),
    plan(ctx) {
      if (ctx.answers.confirm === undefined) return ask({ ask: 'confirm', message: REVERT, action: 'Revert' });
      if (!ctx.answers.confirm) return cancelled();
      return makePlan('Reverting to checkpoint', [{ kind: 'stop' }, ...startSteps(pinned(ctx))]);
    },
  },
  reload,
  rebuildModules,
  sourceChanged,
  setRuntime: {
    admission: 'user',
    applies: (where) => hasEmulator(where) && mounted(where),
    plan: (ctx) => restart(ctx, { kind: 'edit', edit: { edit: 'runtime', on: ctx.command.on } }, 'Runtime changed at'),
  },
  setDsp: {
    admission: 'user',
    applies: (where) => hasEmulator(where) && mounted(where),
    plan: (ctx) => restart(ctx, { kind: 'edit', edit: { edit: 'dsp', on: ctx.command.on } }, 'DSP changed at'),
  },
  // choose a firmware, build its card into the open workspace and switch to the emulator; an empty workspace takes its device as the first target
  setUpEmulator: {
    admission: 'user',
    applies: (where) => !hasEmulator(where) && !hasCard(where),
    plan({ facts, doc, answers }) {
      if (answers.firmware === undefined) return ask({ ask: 'firmware', start: facts.appFirmware });
      if (answers.firmware === null) return cancelled();
      const path = answers.firmware;
      return makePlan('Setting up emulator', [
        {
          kind: 'buildCard',
          build: { mode: 'addEmulator', path, runtime: facts.defaults.runtime, dsp: facts.defaults.dsp },
          text: 'Building card…',
        },
        { kind: 'edit', edit: { edit: isEmpty(doc.doc) ? 'firstEmulator' : 'addedEmulator' } },
        ...(facts.defaults.restoreCheckpoint
          ? []
          : ([{ kind: 'edit', edit: { edit: 'restoreCheckpoint', restore: false } }] satisfies Step[])),
        // the unsaved workspace is its own folder: its card is on disk before it boots, so a page that restarts mid-boot opens the workspace
        // that owns the card and takes it over. A saved workspace keeps its folder until Save.
        ...(doc.slot ? [persistStep({ target: 'folder', capture: 'none', quiet: true, background: false })] : []),
        ...startSteps(path),
        { kind: 'edit', edit: { edit: 'target', target: 'emulator' } },
      ]);
    },
  },
  // the Firmware submenu's Show in the file manager
  revealFirmware: {
    admission: 'user',
    applies: shown,
    plan: () => makePlan('Showing firmware', [{ kind: 'reveal', what: 'firmware' }]),
  },
} satisfies RulesOf<
  | 'start'
  | 'useCurrentFirmware'
  | 'locateFirmware'
  | 'changeFirmware'
  | 'stopEmulator'
  | 'revert'
  | 'reload'
  | 'rebuildModules'
  | 'sourceChanged'
  | 'setRuntime'
  | 'setDsp'
  | 'setUpEmulator'
  | 'revealFirmware'
>;
