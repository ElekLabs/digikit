// The workspace session: the one owner of what the open workspace does. `submit(command)` is the only way to change the document, the card or
// the state: the planner decides (`planner.ts`), the queue admits (`queue.ts`), the executor performs the steps (`executor.ts`) through the
// owners' verbs (`effects.ts`). `explain(command)` is the same planner asked with no answers, so a menu is grey exactly where `submit` would
// refuse. The read side (what the menus, the notice strip and the dialogs show) and the calls firmware makes of the workspace (the start, a new
// firmware, the ticks, the file watcher, a reset) are here too. Everything is built from `deps`: no module-level state, so a test gives fakes.
import { createEffect, createMemo, createSignal } from 'solid-js';
import {
  isEmpty,
  type DspReportSource,
  type QuitDecision,
  type WorkspaceHost,
} from '@digi/workbench-core/host/workspace.ts';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import { createCloseGuard } from '@digi/workbench-core/jobs/close-guard.ts';
import type { JobLogger, JobsApp, JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { LoadResult, LoadSpec } from '../emulator/firmware';
import {
  lastSeenText,
  slowPrompt,
  type HardwareFacts,
  type LeaveAction,
  type LeaveChoice,
} from '../workspace/workspace-decisions';
import { createAutosaver } from '../workspace/workspace-autosaver';
import type { WorkspaceDocumentOwner } from '../workspace/workspace-document';
import type { WorkspaceLayout } from '../workspace/workspace-layout';
import { createWorkspaceTarget } from '../workspace/workspace-target';
import type { Workspaces } from '../workspace/workspaces';
import type { Command, Draft } from './command';
import { createDraftDialog } from './draft-dialog';
import type { PrepareCard } from '../firmware/card-prepare';
import { createEffects } from './effects';
import { createExecutor } from './executor';
import { guarded } from './guard';
import { stopHolds } from './holds';
import { createSessionJobs } from './jobs';
import type { Result } from './plan';
import { admission, claimsOfCommand, explain as explainIn, plan } from './planner';
import { createQueue, type SlowChoice } from './queue';
import { facts as factsOf, type Hold, type RunFacts } from './session-state';
import { createDeviceTarget } from './target/device';
import type { CleanStopDeps } from './target/clean-stop';
import { createEmulatorTarget } from './target/emulator';
import type { CardModules } from './target/stale-modules';
import type { NativeDeps } from './target/takeover';
import type { SetupResult } from '../emulator/run-state';
import { createSetupNotice } from './setup-notice';
import { createStaleModulesNotice } from './stale-modules-notice';
import { createSessionView, NOTICE } from './view';
import type { NoticeAction, Notices } from '../notices/notices';
import { createWorkingCopy } from './working-copy';
import { createWriter } from './writer';
import { errorText } from '@digi/error-text';

export interface SessionDeps {
  host: WorkspaceHost;
  document: WorkspaceDocumentOwner;
  workspaces: Workspaces;
  /** A Save As hands the layout of the old id to the new one. */
  layout: Pick<WorkspaceLayout, 'adopt'>;
  /** The app's jobs: every step run is one visible job with a step text and a Log line per step. */
  jobs: Pick<JobsApp, 'runJob' | 'busy' | 'currentJob' | 'jobs'>;
  /** Where a failed command writes its error line (the app's Log). */
  logJob: JobLogger;
  /** The app's notices: a failed start or save, the recovery offer and why the start was cold are raised here. */
  notices: Notices;
  /** What the runtime of the selected target (emulator or device) reports about its boot when it is not a normal one (the boot monitor's reading); the setup notice shows it. */
  runtimeReport(): string | undefined;
  /** A message for the status bar: a confirmation, or why a command did not run. */
  announce(text: string): void;
  firmware: {
    source(): { path: string } | undefined;
    emulatorLoaded(): boolean;
    /** How the setup after the last boot ended: a failed one is a notice (`setup-notice.ts`). */
    setup(): SetupResult | undefined;
    /** The file watcher is on. */
    watching(): boolean;
    defaultRuntime(): boolean;
    defaultDsp(): boolean;
    /** The default of a new workspace: restore its checkpoint on open (the Settings choice). */
    defaultRestore(): boolean;
    /** The controller loads a card, inside the job of the boot step. */
    load(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }): Promise<LoadResult>;
    /** What a boot does after it, for one an earlier page left running. */
    takeOver(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }): Promise<LoadResult>;
    reloadModules(follow?: () => Promise<void>): Promise<void>;
    stop(): Promise<void>;
    closeWorkspace(): Promise<void>;
  };
  /** What the emulator target reads of the running boot to clear its boot counter before a stop of its own (`target/clean-stop.ts`). */
  runtime: CleanStopDeps;
  /** The native side, which a restart of the page leaves running: its boot, and the session to take over. */
  native: NativeDeps;
  /** The files a new emulator workspace's card holds before its first boot (`firmware/card-prepare.ts`). */
  prepareCard: PrepareCard;
  /** The card against the library, for the modules the runtime refused as stale: what the app's transfer backend gives (`target/stale-modules.ts`). */
  cardModules: CardModules;
  /** What else holds the workspace's emulator and target (`holds.ts`): jobs, a target switch, a recording. */
  holds(): Hold[];
  /**
   * The device on the selected target: its model, OS, runtime and image id, within the protocol's own reply deadlines. Rejects when no device
   * answers. `cancelPending` gives up the requests that wait for it (a stop of the run).
   */
  hardware: { read(): Promise<HardwareFacts>; cancelPending(): void };
  selectTarget(target: Target): Promise<void>;
  /** The app's selected target, and the device id on its MIDI port when that is known. */
  target: { current(): Target; device(): string | undefined };
  /** The time of a device event (the planner reads no clock). */
  now?(): Date;
  /** The questions, asked in the app's own UI (no browser dialog). An abort of `signal` answers Cancel. */
  confirm(message: string, action: string, signal?: AbortSignal, stay?: string): Promise<boolean>;
  /** The question of leaving a workspace with changes: Save, Don't Save or Cancel. An abort of `signal` answers Cancel. */
  decide(
    prompt: { message: string; save: string; discard: string; stay?: string },
    signal?: AbortSignal,
  ): Promise<LeaveChoice>;
  /** The question of a write that takes too long: leave without it, keep waiting, or Cancel. */
  slow(prompt: { message: string; leave: string; wait: string }): Promise<SlowChoice>;
  pickFirmware(start: string | null): Promise<string | null>;
  /** What the live card showed in the performance view is gone with the card. */
  clearCapture(): void;
}

/** How a command that leaves the workspace names itself in the question of a slow write. */
const leaveActionOf = (command: Command): LeaveAction =>
  command.kind === 'quit' ? 'quit' : command.kind === 'close' ? 'close' : 'open';

export function createWorkspaceSession(deps: SessionDeps) {
  const { host, document, workspaces, firmware } = deps;
  const act = (command: Command, label: string): NoticeAction => ({
    label,
    run: () => void submit(command),
    disabled: () => !explain(command).enabled,
  });
  const view = createSessionView({
    notices: deps.notices,
    failureActions: (action) =>
      action === 'locate-firmware'
        ? [act({ kind: 'locateFirmware' }, 'Locate Firmware…')]
        : action === 'use-current-firmware'
          ? [act({ kind: 'useCurrentFirmware' }, 'Use Current Firmware')]
          : [],
    recoveryActions: () => [
      act({ kind: 'restoreRecovery' }, 'Restore Unsaved Changes'),
      act({ kind: 'discardRecovery' }, 'Discard'),
    ],
    restoreActions: () => [act({ kind: 'setRestoreCheckpoint', restore: true }, 'Turn on')],
    restoreOn: () => document.current()?.emulator?.restoreCheckpoint,
  });
  const draftDialog = createDraftDialog();
  /**
   * The session's state beyond what the document and the queue say: quitting is entered by the Quit's last step, with who keeps the
   * workspace (`hostKeeps`: the host, because the card could not be read).
   */
  const [state, setState] = createSignal<'running' | 'quitting' | 'hostKeeps'>('running');
  const workingCopy = createWorkingCopy({ host, document });
  const jobs = createSessionJobs(deps.jobs);
  const closeGuard = createCloseGuard(deps.jobs);
  /** What the open workspace's document declares: the emulator and the device are its targets, and a write asks the one it has. */
  const device = createDeviceTarget({
    document,
    appTarget: deps.target.current,
    select: deps.selectTarget,
    ...deps.hardware,
  });
  const writer = createWriter({
    host,
    document,
    workspaces,
    workingCopy,
    view,
    jobs,
    announce: deps.announce,
    // each target gives what it can: the emulator its card, a device nothing
    capture: (mode) =>
      [emulator, device].map((target) => target.capture(mode)).find(({ capture }) => capture !== 'none') ?? {
        capture: 'none',
      },
  });
  const emulator = createEmulatorTarget({
    host,
    document,
    workspaces,
    appTarget: deps.target.current,
    select: deps.selectTarget,
    firmware,
    runtime: deps.runtime,
    native: deps.native,
    cardModules: deps.cardModules,
    log: deps.logJob,
    app: () => ({ path: firmware.source()?.path, runtime: firmware.defaultRuntime(), dsp: firmware.defaultDsp() }),
    // the boot's end is an event of the session: the planner decides what, if anything, it writes
    booted: () => void submit({ kind: 'checkpoint' }),
    coldNotice: view.coldNotice,
    clearCapture: deps.clearCapture,
  });

  /**
   * What firmware reports, as values that change when the answer does: a status that ticks or a source that is read again with the same file
   * wakes no menu.
   */
  const reported = {
    source: createMemo(() => firmware.source()?.path),
    watching: createMemo(firmware.watching),
    emulatorLoaded: createMemo(firmware.emulatorLoaded),
  };
  const isSlot = () => {
    const root = document.root();
    return root !== undefined && workspaces.isSlot(root);
  };
  /** What others hold: the session's own jobs are left out when the holds are made (`holds.ts`), by their owner tag. */
  const holds = deps.holds;
  /** The facts of the session now; `queued: false` leaves the queue's own state out (a run plans its own command without its own run in the way). */
  const read = (queued: boolean, beside?: { others(): RunFacts[] }) =>
    factsOf({
      document,
      queue: {
        run: () => (queued ? queue.run() : undefined),
        next: () => (queued ? queue.next() : undefined),
        sides: () => (beside ? beside.others() : queued ? queue.sides() : []),
      },
      targets: () => ({ emulator: emulator.facts(), device: device.facts() }),
      quitting: () => state() !== 'running',
      slot: isSlot,
      slotRoot: workspaces.slotRoot,
      card: emulator.mount,
      cardStarting: emulator.starting,
      recoveryOffered: () => deps.notices.has(NOTICE.recovery),
      copied: workingCopy.copied,
      holds,
      closeWarning: closeGuard.warning,
      target: deps.target.current,
      firmware: {
        source: reported.source,
        watching: reported.watching,
        emulatorLoaded: reported.emulatorLoaded,
        defaultRuntime: firmware.defaultRuntime,
        defaultDsp: firmware.defaultDsp,
        defaultRestore: firmware.defaultRestore,
      },
    });

  const effects = createEffects({
    host,
    document,
    workspaces,
    layout: deps.layout,
    emulator,
    device,
    writer,
    workingCopy,
    view,
    logJob: deps.logJob,
    stopWork: closeGuard.stopWork,
    prepareCard: deps.prepareCard,
    announce: deps.announce,
    enterQuitting: (hostKeeps) => setState(hostKeeps ? 'hostKeeps' : 'quitting'),
    ask: {
      confirm: deps.confirm,
      decide: deps.decide,
      pickFirmware: deps.pickFirmware,
      draft: draftDialog.ask,
    },
  });
  const executor = createExecutor({
    // a run of its own plans without its own run in the way; a run beside another sees it (a Save beside a boot reads `booting`)
    plan: (command, answers, beside) => plan(read(!!beside, beside), command, answers),
    ask: effects.ask,
    perform: effects.perform,
    jobs,
    logFailure: effects.logFailure,
  });
  const queue = createQueue({
    admission: (command) => admission(read(true), command),
    claims: (command) => claimsOfCommand(command.kind),
    execute: executor.execute,
    stopHolds: () => stopHolds({ jobs: deps.jobs }),
    slow: (command) => deps.slow(slowPrompt(leaveActionOf(command))),
  });

  /** The host keeps the latest document and its place in memory: when this page cannot answer at quit, the host persists it. */
  const track = () => {
    const doc = document.current();
    const root = document.root();
    return host.track(doc && root ? doc : null, doc && root ? root : null);
  };
  createEffect(() => void track().catch(() => {}));

  async function submit(command: Command): Promise<Result> {
    const result = await queue.submit(command);
    // a command that cannot run now says why in the status bar; the timer's and the device's events say nothing
    if (result.kind === 'refused' && result.why === 'wait') deps.announce(result.reason);
    return result;
  }
  /** Submit a command and answer whether it ran to its end. */
  const ran = async (command: Command) => (await submit(command)).kind === 'done';
  const explain = (command: Command) => explainIn(read(true), command);

  createStaleModulesNotice({
    notices: deps.notices,
    stale: () => emulator.facts().staleModules,
    action: act({ kind: 'updateCardModules' }, 'Update Card Modules'),
  });
  createSetupNotice({
    notices: deps.notices,
    emulator: () => deps.target.current().kind === 'emulator',
    setup: firmware.setup,
    runtimeReport: deps.runtimeReport,
  });
  createAutosaver({ submit, document });
  const { warning } = createWorkspaceTarget({
    target: deps.target,
    document,
    now: deps.now ?? (() => new Date()),
    submit,
  });

  const saved = () => document.workspace();

  return {
    submit,
    /** What a menu, a shortcut or a button shows of a command now. */
    explain,
    /** The guard of a handler that is not a session command (the Rename popover): it acts only where the planner enables it. */
    act: guarded(explain, deps.announce),
    /** The app is asked to close or quit: whether it may now, and who keeps the workspace. */
    quit: async (): Promise<QuitDecision> => {
      if (!(await ran({ kind: 'quit' }))) return 'stay';
      if (state() !== 'hostKeeps') return 'quit';
      // the host writes what it tracks: it has the latest document before it goes, also when the quit's own cleanup made it drop it
      await track();
      return 'keep';
    },
    /** The workspace's emulator is starting: its card is mounted or booting and not yet running. */
    starting: emulator.starting,
    /** The runtime and DSP choices the mounted card booted with; none while no card runs. */
    choices: emulator.choices,
    /** Something holds the workspace: another owner's hold or a run of the session. */
    occupied: () => holds().length > 0 || !!queue.run(),

    // the read side
    /** The open workspace with its current document, as the user has it. */
    saved,
    dspWorkspace: view.dspWorkspace,
    /** The mounted working card. */
    card: emulator.mount,
    name: () => document.current()?.name ?? '',
    /** The open workspace has no target yet: there is nothing to save (the one predicate of absence, `isEmpty`). */
    empty: () => {
      const doc = document.current();
      return !doc || isEmpty(doc);
    },
    recent: workspaces.recent,
    busy: () => deps.jobs.busy('library') || deps.jobs.busy('emulator'),
    /** The running workspace job, for the progress text of the draft dialog. */
    job: () => {
      const current = deps.jobs.currentJob();
      return current && (current.group === 'library' || current.group === 'emulator') ? current : undefined;
    },
    /** The New Workspace dialog is open: the inquiry of a New is pending. */
    draft: draftDialog.open,
    /** The draft dialog's own error line (a failed firmware picker). */
    draftError: draftDialog.error,
    /** The document has changes the folder does not have (a changed card is asked separately). What a device showed is not one. */
    edited: () => document.changed(),
    /** The New Workspace dialog's Create answers the question the New command asked, its dismissal answers Cancel. */
    answerDraft: (draft: Draft) => draftDialog.answer(draft),
    dismissDraft: () => draftDialog.answer(null),
    /** The workspace a capture belongs to: on the emulator with its working card; on hardware just the workspace and the target (no checkpoint). */
    captureContext: (target: 'emulator' | 'hardware') => {
      const workspace = saved()?.document;
      if (!workspace) return undefined;
      if (target === 'hardware') return { id: workspace.id, saved_checkpoint: null, working_card: false, target };
      return emulator.mount()
        ? {
            id: workspace.id,
            saved_checkpoint: workspace.emulator?.card.checkpoint ?? null,
            working_card: true,
            target,
          }
        : undefined;
    },
    hasEmulator: () => !!saved()?.document.emulator,
    /** The Target menu's warning: the connected device is another model than the workspace's. */
    warning,
    /** The Target menu's state of the emulator, from the emulator target's own lifecycle: it goes on while another target is selected. */
    emulatorLifecycle: () => emulator.facts().lifecycle,
    emulatorCardHeld: () => emulator.facts().active,
    /** The Target menu's detail of the device: what the workspace saw on it last. */
    hardwareDetail: () => lastSeenText(saved()?.document.hardware?.lastSeen),
    /** Whether the open workspace restores its checkpoint on open; none without an emulator section. */
    restoreCheckpoint: () => saved()?.document.emulator?.restoreCheckpoint,
    /** The firmware file a new workspace would use: the app's current one. */
    firmwarePath: () => firmware.source()?.path,
    /** The firmware picker of the New Workspace dialog: the file chosen, or nothing; a failed picker is the dialog's error line (the dialog is modal, a notice would be behind it). */
    chooseFirmware: async () => {
      draftDialog.retry();
      try {
        return await deps.pickFirmware(firmware.source()?.path ?? null);
      } catch (e) {
        const text = `Choosing firmware failed. ${errorText(e)}`;
        draftDialog.fail(text);
        deps.notices.record('error', text, e);
        return null;
      }
    },
    /** The DSP selection of the DSP page: a refusal or a failure reaches the page as an error. */
    saveDsp: async (module: string, source?: DspReportSource) => {
      const result = await submit(source ? { kind: 'dspReport', module, source } : { kind: 'dspModule', module });
      if (result.kind === 'refused' && result.why === 'invalid') throw new Error(result.reason);
      if (result.kind === 'failed')
        throw result.error instanceof Error ? result.error : new Error(String(result.error));
    },

    // what firmware calls of the workspace
    /** What the app does at its start (`startupPlan`). */
    startup: async (launch: Pick<EmuLaunch, 'loaded' | 'syx' | 'card' | 'runtime'>, loadOnStart: boolean) => {
      // what the native side kept through a restart of the page is a fact of the plan: read before it is made
      await emulator.observe();
      void (await submit({ kind: 'startup', launch, loadOnStart }));
    },
    /** A firmware (the command line, Choose file) makes a new unsaved workspace that replaces the slot. */
    newFromFirmware: (input: { path: string; card?: string; runtime?: boolean; name?: string }) =>
      ran({ kind: 'newFromFirmware', ...input }),
    /** The runtime tick with a workspace open: the document has the choice (saved with the next save) and the workspace restarts on it. */
    setRuntime: async (on: boolean) => void (await submit({ kind: 'setRuntime', on })),
    /** The DSP tick with a workspace open: the document has the choice (saved with the next save) and the workspace restarts on it. */
    setDsp: async (on: boolean) => void (await submit({ kind: 'setDsp', on })),
    setRestoreCheckpoint: async (restore: boolean) => void (await submit({ kind: 'setRestoreCheckpoint', restore })),
    /** The firmware file changed: a workspace that follows it reloads (the planner decides). */
    sourceChanged: async () => void (await submit({ kind: 'sourceChanged' })),
    /** The emulator's own reset with a workspace open: a reload of its card. */
    reload: async (why: string) => void (await submit({ kind: 'reload', cold: false, why })),
  };
}

export type WorkspaceSession = ReturnType<typeof createWorkspaceSession>;
