// The emulator target of the open workspace, and the verbs of its session over its card (`workspace-card.ts` owns the card's state: the mount, the card
// being started, the baseline digest). `boot` starts a mounted card, `reboot` loads the running one again from the document, `rebuild` applies the modules, `adopt`
// takes an emulator the launcher already loaded, `detach` lets go. Every load reads the document as it is now (`cardSpec`, `appSpec`), so a first boot, a
// Reload, a Cold Boot and a Runtime tick are the same call with other choices; the saved running state is read at each of them too.
// What belongs inside a boot is here: the retry without the image pin on the unsaved workspace, the card's setup record, and the resume facts.
// A verb is run by the session's step, in the job the executor opened for it. The run's signal stops a load at any phase (the load ends `cancelled`),
// and a first boot that was stopped lets everything it started go: the emulator is stopped and the card released.
import { createSignal } from 'solid-js';
import {
  emulatorOf,
  type WorkspaceCapture,
  type WorkspaceDocument,
  type WorkspaceHost,
} from '@digi/workbench-core/host/workspace.ts';
import type { JobHandle, JobLogger } from '@digi/workbench-core/jobs/jobs.ts';
import type { StaleModules } from '@digi/workbench-core/modules/stale-modules.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { LoadResult, LoadSpec } from '../../emulator/firmware';
import { coldNotice, resumeFacts, type ColdNotice } from '../../emulator/resume';
import { createCleanStop, type CleanStopDeps } from './clean-stop';
import { createStaleModules, type CardModules } from './stale-modules';
import { errorText } from '@digi/error-text';
import { createWorkspaceCard, type Mounted } from './workspace-card';
import { createTakeover, type NativeDeps } from './takeover';
import { targetKindOf } from '../../workspace/workspace-decisions';
import type { WorkspaceDocumentOwner } from '../../workspace/workspace-document';
import { needsSetUp, withCardSetUp, withFirmwarePath, withFollow, withoutImagePin, withoutResume } from '../../workspace/workspace-edits';
import { onRefusedStart, StartRefused } from '../../workspace/workspace-failure';
import type { Workspaces } from '../../workspace/workspaces';
import type { StepResult } from '../executor';
import type { EmulatorFacts, NativeFacts, TargetCapture, TargetRun, WorkspaceTarget } from './target';

/**
 * The planner's facts of the emulator target: the document has an emulator section, the app's target is the emulator, and what the card is doing.
 * The lifecycle is the emulator's own, independent of the card: starting while a boot runs (this page's, or one an earlier page left), running
 * when the firmware reports a loaded emulator (a launcher's included), stopped otherwise.
 */
export const emulatorFacts = (
  doc: WorkspaceDocument | undefined,
  appTarget: Target,
  state: {
    active: boolean;
    booting: boolean;
    mounted: boolean;
    loaded: boolean;
    native: NativeFacts;
    staleModules: StaleModules;
  },
): EmulatorFacts => {
  const { mounted, loaded, ...rest } = state;
  return {
    declared: !!doc?.emulator,
    selected: targetKindOf(appTarget) === 'emulator',
    // a card that is mounted for a start and not yet booted is starting too: `active` counts it, and `mounted` is only a card that has booted
    lifecycle: state.booting || state.native.booting || (state.active && !mounted) ? 'starting' : loaded ? 'running' : 'stopped',
    ...rest,
  };
};

export interface EmulatorTargetDeps {
  host: Pick<WorkspaceHost, 'mount' | 'release' | 'cardOwner' | 'resumePair' | 'digest' | 'preserve' | 'refollow'>;
  native: NativeDeps;
  document: Pick<WorkspaceDocumentOwner, 'workspace' | 'current' | 'root' | 'edit'>;
  workspaces: Pick<Workspaces, 'isSlot'>;
  appTarget(): Target;
  /** The app's target switch. */
  select(target: Target): Promise<void>;
  firmware: {
    load(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }): Promise<LoadResult>;
    /** What a boot does after it, for one an earlier page left (`takeover.ts`). */
    takeOver(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }): Promise<LoadResult>;
    reloadModules(follow?: () => Promise<void>): Promise<void>;
    /** The emulator is loaded: it runs a firmware, whoever loaded it (the run state's own answer, `emulator/run-state.ts`). */
    emulatorLoaded(): boolean;
    /** Stop the emulator inside the caller's job. */
    stop(): Promise<void>;
    /** Stop the emulator as a job of its own, when it runs one. */
    closeWorkspace(): Promise<void>;
  };
  /** The card against the library (`stale-modules.ts`), and where the Log is written. */
  cardModules: CardModules;
  log: JobLogger;
  /** What the clean stop reads of the running boot (`clean-stop.ts`). */
  runtime: CleanStopDeps;
  /** The firmware file and the choices of the app, as they are now: what an adopted emulator loads. */
  app(): { path: string | undefined; runtime: boolean; dsp: boolean };
  /** A cold boot of the card finished (not a resume of its checkpoint): an event for the session, which plans the checkpoint of it. */
  booted(): void;
  /** A start says why it began cold (none: the open's own note). */
  coldNotice(notice: ColdNotice | undefined): void;
  /** What the live card showed in the performance view is gone with it. */
  clearCapture(): void;
}

export interface EmulatorTarget extends WorkspaceTarget {
  facts(): EmulatorFacts;
  /** Let go of the emulator: it stops and its card is released. */
  detach(): Promise<void>;
  /** The mounted working card, while the emulator runs one. */
  mount(): string | undefined;
  /** A card is starting. */
  starting(): boolean;
  /** The runtime and DSP choices the mounted card booted with; none while no card runs. */
  choices(): { runtime: boolean; dsp: boolean } | undefined;
  /** The card a write captures: the mounted one, or the one that starts (its first checkpoint is written before it is the workspace's card). */
  held(): string | undefined;
  /** Mount the document's card (on the firmware `replacement`, when given), as the user has it now. */
  mountCard(replacement?: string): Promise<void>;
  /**
   * Boot the mounted card (`how.cold`: without its checkpoint, a Cold Boot of an emulator that does not run). A start that runs the card (a degraded one
   * included: the setup's failure is the run state's, `emulator/run-state.ts`) holds it; every other end stops what it loaded and lets the card go.
   * Stopped by `signal`: the step ends `cancelled`.
   */
  boot(why: string, signal: AbortSignal, run: TargetRun, how?: { cold: boolean }): Promise<StepResult>;
  /** Read what the native side holds now: a boot under way, and whose card it loads or runs. The planner reads it as `facts().native`. */
  observe(): Promise<void>;
  /** Wait for the boot the native side runs to end. A stop of `signal` cancels that boot. A boot that failed leaves nothing to take over. */
  settle(signal: AbortSignal): Promise<void>;
  /**
   * The emulator the native side runs is the workspace's emulator now: nothing is booted. It runs the card it mounted (a boot a restarted page
   * left), which gets the work a boot gives (setup, the checkpoint after a cold boot), else the launcher's file.
   */
  adopt(signal: AbortSignal, run: TargetRun): Promise<StepResult>;
  /**
   * Load the running emulator again from the document as it is now, keeping its card. A load that did not boot leaves what the controller reports:
   * the card stays with an image that still runs and is let go when nothing runs. A stop of `signal` leaves it running what it loaded.
   */
  reboot(how: 'reload' | 'cold', why: string, signal: AbortSignal, run: TargetRun): Promise<StepResult>;
  /** The controller builds the stale modules and applies them to the running session. */
  rebuild(): Promise<void>;
  /** Rebuild the library modules `ids` (the refused ones), install them on the card and restart once; each module's outcome is a line of the run. */
  updateCardModules(ids: string[], run: TargetRun): Promise<void>;
  /** The card's own state is kept for the next write of the running card. */
  preserve(): Promise<void>;
  /** The unsaved workspace takes its firmware file as it is now; a pinned one is left as it is. */
  refollow(): Promise<void>;
  /** The digest of the live card when it differs from the last checkpoint. */
  change(): Promise<string | undefined>;
}

/** What a load of an emulator without a workspace card adds: nothing. */
const NO_CARD = { needsSetUp: false, resume: undefined } satisfies LoadSpec['workspace'];

export function createEmulatorTarget(options: EmulatorTargetDeps): EmulatorTarget {
  const { host, document, firmware } = options;
  const cardState = createWorkspaceCard({ host });
  /** A start or reload is under way. */
  const [booting, setBooting] = createSignal(false);
  const cleanStop = createCleanStop(options.runtime);
  /** The native side, which a restart of the page leaves running (`takeover.ts`). */
  const takeover = createTakeover({
    native: options.native,
    host,
    cardSpec: (card) => cardSpec(card, emulatorOf(document.current()!).firmware.path, { cold: false, pin: true }),
    takeOver: (spec, why, run) => loadingCard(spec, run.signal, () => firmware.takeOver(spec, why, run)),
    hold: holdCard,
    booted: options.booted,
    holdLauncher,
    abandon: (card, cause) => abandon(card, cause),
  });
  /** The card's modules the runtime refused as stale, and their update (`stale-modules.ts`): read for the open workspace's device, while the emulator is the app's target. */
  const stale = createStaleModules({ ...options, device: () => document.current()?.device, booting });

  /** The workspace follows its firmware file: the unsaved one. A saved workspace pins its build. */
  const follows = () => {
    const root = document.root();
    return root !== undefined && options.workspaces.isSlot(root);
  };

  /** What an emulator the launcher loaded loads again: the app's file and choices, and none of a card's. */
  function appSpec(how: { cold: boolean }): LoadSpec {
    const app = options.app();
    if (!app.path) throw new Error('No firmware is loaded.');
    return {
      path: app.path,
      card: undefined,
      runtime: app.runtime,
      dsp: app.dsp,
      ...(how.cold && { cold: 'asked' as const }),
      workspace: NO_CARD,
    };
  }

  /**
   * What the controller loads for the workspace's `card`, read from the document as it is now: its pin, its checkpoint and its saved running
   * state (read from the host at this load, so a Save that wrote a newer pair is the one offered). `pin`: whether the document's image pin is
   * offered (a changed choice drops it).
   */
  async function cardSpec(card: string, firmwarePath: string, how: { cold: boolean; pin: boolean }): Promise<LoadSpec> {
    const root = document.root();
    const doc = document.current();
    if (!root || !doc) throw new Error('No workspace is open.');
    const origin = emulatorOf(doc);
    const fw = origin.firmware;
    const pair = origin.restoreCheckpoint ? await host.resumePair(root, doc, card) : null;
    return {
      path: firmwarePath,
      card,
      runtime: fw.runtime,
      dsp: fw.dsp,
      sourceSha256: fw.sha256,
      ...(how.pin && fw.imageSha256 ? { imageSha256: fw.imageSha256 } : {}),
      // the saved running state, when the document restores it: the controller takes it into its store if it matches the boot
      ...(pair && { resumePair: pair }),
      // a Cold Boot of this once is the reason, whatever the setting says
      ...(how.cold ? { cold: 'asked' as const } : !origin.restoreCheckpoint && { cold: 'restore-off' as const }),
      // the one rule of the setup is the document's (`needsSetUp`); the running state is read with the pair, so both are of the same moment
      workspace: { needsSetUp: needsSetUp(origin.card), resume: resumeFacts(doc) },
    };
  }

  /** One load of `card` inside the run's job: its spec read now, stopped by the run's signal. */
  async function loadCard(
    card: string | undefined,
    firmwarePath: string,
    how: { cold: boolean; pin: boolean; retriesUnpinned?: boolean },
    why: string,
    signal: AbortSignal,
    run: TargetRun,
  ): Promise<LoadResult> {
    const retriesUnpinned = how.retriesUnpinned;
    if (card === undefined)
      return firmware.load({ ...appSpec(how), retriesUnpinned }, why, { job: run.job!, signal });
    const spec = { ...(await cardSpec(card, firmwarePath, how)), retriesUnpinned };
    return loadingCard(spec, signal, () => firmware.load(spec, why, { job: run.job!, signal }));
  }

  /**
   * A load of the workspace's card, whoever started its boot: the stale fact starts clear, and what the load reports is acted on. The notice of a cold
   * start and the record of a checkpoint the load did not use follow every boot that ran (a later refusal or stop of the install does not undo them);
   * the card's setup and the runtime's verdict on the modules follow a load that runs the card. All are the target's, not the load's.
   */
  async function loadingCard(spec: LoadSpec, signal: AbortSignal, load: () => Promise<LoadResult>): Promise<LoadResult> {
    const report = stale.begin();
    const result = await load();
    const { outcome } = result;
    if (outcome) {
      options.coldNotice(coldNotice(outcome, !!spec.workspace.resume?.resume));
      // the card named a checkpoint this load did not use: its record in the document is stale now
      if (outcome.kind === 'cold' && outcome.dropToken) document.edit(withoutResume);
    }
    if (result.kind !== 'running') return result;
    if (result.setup === 'installed') document.edit(withCardSetUp);
    // a used card keeps the modules it has: the runtime's verdict on each goes to the stale fact (a module built for another runtime stays refused)
    if (!spec.workspace.needsSetUp) report(result.outcome.kind === 'resumed' ? options.runtime.loadStates : options.runtime.modulesLoaded);
    return result;
  }

  /** The first boot of a mounted card: retry once without the image pin when the unsaved workspace follows the build. */
  async function start(mounted: Mounted, why: string, signal: AbortSignal, run: TargetRun, cold: boolean) {
    const load = (pin: boolean) => {
      const retriesUnpinned = pin && follows();
      return loadCard(mounted.card, mounted.firmwarePath, { cold, pin, retriesUnpinned }, why, signal, run);
    };
    let result = await load(true);
    // the unsaved workspace follows the current build: it drops the pin and starts again. A saved one keeps its pin and offers the action.
    if (result.kind === 'refused' && onRefusedStart(result.reason, follows()) === 'retry-unpinned') {
      document.edit(withoutImagePin);
      result = await load(false);
    }
    if (result.kind === 'refused') throw new StartRefused(result.reason);
    return result;
  }

  /** The target runs `card`, with the choices the document pins: its running state, its baseline and the clean stop's watch. */
  async function holdCard(name: string) {
    const fw = emulatorOf(document.current()!).firmware;
    await cardState.hold(name, { runtime: fw.runtime, dsp: fw.dsp });
    cleanStop.watch();
  }

  /** The emulator the launcher loaded: it loads its file again with the app's choices, and has no card. */
  function holdLauncher() {
    const app = options.app();
    cardState.holdLauncher({ runtime: app.runtime, dsp: app.dsp });
    cleanStop.watch();
  }

  /**
   * The one rule of the card: the target holds it exactly while the controller runs something on it, and lets it go only after a confirmed stop. The
   * host refuses the release of a card an emulator runs, and that refusal is not swallowed: it is the caller's, except beside an error that is already
   * the cause of this end (`cause`), where it is logged.
   */
  async function guarded(cause: unknown, work: () => Promise<void>) {
    try {
      await work();
    } catch (error) {
      if (cause === undefined) throw error;
      options.log({ group: 'emulator', level: 'warn', text: 'The card could not be let go', detail: errorText(error) });
    }
  }

  /**
   * A card is let go (`card`: none for the emulator the launcher loaded, which has none): the host releases it, and only a confirmed release
   * forgets its state. A refused release leaves the card held, as the emulator that may still run it.
   */
  async function letGo(card: string | undefined) {
    if (card !== undefined) await cardState.release(card);
    cardState.forget();
  }

  /**
   * A start that did not run `card` ends here, whatever its cause (refused, stopped, thrown): the emulator it loaded is stopped, then the card is let
   * go, so the target holds both or neither. A stop that fails leaves the emulator running, so the card stays held with it (`holdCard`).
   */
  async function abandon(card: string, cause?: unknown) {
    await guarded(cause, async () => {
      if (firmware.emulatorLoaded()) {
        try {
          await firmware.stop();
        } catch (error) {
          if (firmware.emulatorLoaded()) await holdCard(card);
          throw error;
        }
      }
      await letGo(card);
    });
  }

  /**
   * A load of the running emulator ended without running the card: the run state is what the controller reports. One that still runs an image (a
   * refused reload restored the session, a cancelled one never replaced it) keeps its card; one that runs nothing lets it go.
   */
  async function keepOrRelease(card: string | undefined, cause?: unknown) {
    if (firmware.emulatorLoaded()) return;
    await guarded(cause, () => letGo(card));
  }

  const target: EmulatorTarget = {
    kind: 'emulator',
    owns: (candidate) => candidate.kind === 'emulator',
    facts: () =>
      emulatorFacts(document.current(), options.appTarget(), {
        active: cardState.active(),
        booting: booting(),
        mounted: !!cardState.mount(),
        loaded: firmware.emulatorLoaded(),
        native: takeover.facts(),
        staleModules: stale.current(),
      }),
    mount: cardState.mount,
    starting: () => !!cardState.starting(),
    choices: cardState.choices,
    held: cardState.held,

    capture(mode: WorkspaceCapture): TargetCapture {
      const card = target.held();
      return card && mode !== 'none' ? { capture: mode, card } : { capture: 'none' };
    },

    async attach() {
      try {
        await options.select({ kind: 'emulator' });
      } catch (error) {
        // a card mounted for a start whose target could not be selected is never booted: it is let go here
        await guarded(error, () => cardState.releasePending());
        throw error;
      }
    },

    async mountCard(replacement?: string) {
      const workspace = document.workspace();
      if (!workspace) throw new Error('No workspace is open.');
      // the card is built from the document: the pin (runtime, DSP) and the checkpoint
      const mounted = await host.mount(workspace.root, workspace.document, replacement);
      const pin = emulatorOf(workspace.document).firmware;
      if (mounted.firmwarePath !== pin.path) document.edit((doc) => withFirmwarePath(doc, mounted.firmwarePath));
      cardState.begin(mounted);
    },

    async boot(why, signal, run, how = { cold: false }): Promise<StepResult> {
      const mounted = cardState.starting();
      if (!mounted || !document.root()) throw new Error('No card is mounted.');
      setBooting(true);
      let resumed = false;
      try {
        let result: LoadResult | { kind: 'cancelled'; started: boolean };
        try {
          result = signal.aborted ? { kind: 'cancelled', started: false } : await start(mounted, why, signal, run, how.cold);
        } catch (error) {
          await abandon(mounted.card, error);
          throw error;
        }
        if (result.kind === 'cancelled') {
          await abandon(mounted.card);
          return { kind: 'cancelled' };
        }
        resumed = result.outcome.kind === 'resumed';
      } finally {
        cardState.endStart();
        setBooting(false);
      }
      await holdCard(mounted.card);
      run.notice('Card mounted.');
      if (!resumed) options.booted();
    },

    observe: takeover.observe,
    settle: takeover.settle,
    adopt: takeover.adopt,

    async reboot(how, why, signal, run): Promise<StepResult> {
      if (!firmware.emulatorLoaded()) throw new Error('No firmware is loaded.');
      // a loaded emulator is held (`holdCard`, `holdLauncher`): its card and the choices it booted with
      const current = cardState.bootedWith()!;
      if (signal.aborted) return { kind: 'cancelled' };
      const fw = document.current()?.emulator?.firmware;
      // another runtime or DSP choice is another image: the pin of the old one is dropped
      const changed = !!fw && (fw.runtime !== current.runtime || fw.dsp !== current.dsp);
      setBooting(true);
      let result: LoadResult;
      try {
        await cleanStop.markCleanStop();
        result = await loadCard(current.card, fw?.path ?? '', { cold: how === 'cold', pin: !changed }, why, signal, run);
      } catch (error) {
        await keepOrRelease(current.card, error);
        throw error;
      } finally {
        setBooting(false);
      }
      if (result.kind === 'refused') {
        // nothing booted: the target holds the card while the controller still runs an image (a restored session), else it lets it go
        const refused = new Error(result.reason ?? 'The load failed. See the Log.');
        await keepOrRelease(current.card, refused);
        throw refused;
      }
      if (result.kind === 'cancelled') {
        // the cancel stays the result; a release the host refuses is reported beside it
        await keepOrRelease(current.card, new Error('The load was cancelled.'));
        return { kind: 'cancelled' };
      }
      cleanStop.watch();
      if (fw) cardState.choose({ runtime: fw.runtime, dsp: fw.dsp });
      if (result.outcome.kind !== 'resumed' && current.card !== undefined) options.booted();
    },

    async rebuild() {
      await firmware.reloadModules(follows() ? () => target.refollow() : undefined);
    },
    updateCardModules: (ids, run) => stale.update(ids, run),
    preserve: cardState.preserve,

    async refollow() {
      const root = document.root();
      if (!root || !follows()) return;
      const followed = await host.refollow(root);
      document.edit((doc) => withFollow(doc, followed.sha256, followed.device));
    },

    async detach() {
      // a card that was mounted for a start that never began (the run was stopped between the two steps) is let go too
      await cardState.releasePending();
      const card = cardState.mount();
      // a card's emulator, and one the launcher loaded (it has no card): either runs until it is stopped here. The run state decides, not the card:
      // an emulator that runs without a held card is stopped too
      if (firmware.emulatorLoaded() || card) {
        await cleanStop.markCleanStop();
        // a stop that fails throws here: the emulator may still run, so the card stays held and the failure is the caller's
        await firmware.closeWorkspace();
        await letGo(card);
      }
      stale.clear();
      options.clearCapture();
    },

    change() {
      const emulator = document.current()?.emulator;
      return emulator ? cardState.changed(emulator.card.checkpoint) : Promise.resolve(undefined);
    },
  };
  return target;
}
