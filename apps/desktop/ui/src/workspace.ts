import { batch, createEffect, createMemo, createSignal, getOwner, on, onCleanup, untrack } from 'solid-js';
import type {
  DspReportSource,
  SavedWorkspace,
  WorkspaceDocument,
  WorkspaceHost,
  WorkspaceRecoveryOffer,
} from '@digi/workbench-core/host/workspace.ts';
import { emulatorOf, forkedDocument } from '@digi/workbench-core/host/workspace.ts';
import { validModuleId } from '@digi/workbench-core/host/module-id.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { WorkspaceBoot } from './emulator/firmware';
import { startupPlan } from './startup-plan';
import { resumeFacts } from './emulator/resume';
import { createAutosave } from './workspace-autosave';
import { createWorkspaceDocument } from './workspace-document';
import {
  withAttachment,
  withDsp,
  withDspModule,
  withEmulator,
  withFirmwarePath,
  withFollow,
  withLastSeen,
  withName,
  withRestoreCheckpoint,
  withRuntime,
  withTarget,
  withoutResume,
} from './workspace-edits';
import { createLifecycle } from './workspace-lifecycle';
import { createPersister, type JobOutcome, type PersistRequest } from './workspace-persister';
import type { Workspaces } from './workspaces';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import { JobBusyError, type JobHandle, type JobLogger, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import { startFailure, type WorkspaceFailure } from './workspace-failure';
import {
  closePrompt,
  lastSeenText,
  lastSeenWrite,
  leaveVerdict,
  modelWarning,
  recoveryOffer,
  saveScope,
  type LeaveAction,
  type LeaveChoice,
  targetKindOf,
  targetWrite,
  type HardwareFacts,
} from './workspace-decisions';

const UNTITLED = 'Untitled Workspace';
/** The id of a new workspace: one plain folder name (the host names the working folder by it). */
const newWorkspaceId = () => `ws-${crypto.randomUUID()}`;

export function createWorkspace(options: {
  host: WorkspaceHost;
  pickFirmware(start: string | null): Promise<string | null>;
  firmware: {
    source(): { path: string } | undefined;
    emulatorLoaded(): boolean;
    defaultRuntime(): boolean;
    defaultDsp(): boolean;
    /** The default of a new workspace: restore its checkpoint on open (the Settings choice). */
    defaultRestore(): boolean;
    bootWorkspace(pin: WorkspaceBoot): Promise<boolean>;
    setWorkspaceRuntime(runtime: boolean): Promise<void>;
    setWorkspaceDsp(dsp: boolean): Promise<void>;
    setWorkspaceFollow(follow: WorkspaceBoot['follow']): void;
    updateWorkspaceBuild(imageSha256: string | null): void;
    closeWorkspace(): Promise<void>;
  };
  workspaces: Workspaces;
  /** The app's jobs: every workspace action runs as one visible job with a step text and a Log line per step. */
  jobs: Pick<JobsApp, 'runJob' | 'busy' | 'currentJob'>;
  /** Where a failed action writes its error line (the app's Log). */
  logJob: JobLogger;
  /** The shell's last-event text in the status bar. */
  announce(text: string): void;
  selectEmulator(): Promise<void>;
  /**
   * The device on the selected target: its model, OS, runtime and image id. With a port, that port is selected first (the New Workspace dialog
   * identifies the device it is given). Rejects when no device answers.
   */
  hardware: { read(port?: string): Promise<HardwareFacts> };
  selectTarget(target: Target): Promise<void>;
  /** The app's selected target, and the device id on its MIDI port when that is known (the document keeps both). */
  target: { current(): Target; device(): string | undefined };
  /** Asks in the app's own UI (no browser dialog). */
  confirm(message: string, action: string): Promise<boolean>;
  /** The question of leaving a workspace with changes: Save, Don't Save or Cancel. */
  decide(prompt: { message: string; save: string; discard: string }): Promise<LeaveChoice>;
  blocked(): boolean;
  openCapture(file: Pick<File, 'name' | 'text'>): Promise<void>;
  clearCapture(): void;
}) {
  const { host, firmware, workspaces } = options;
  /** The open workspace: its document as the user has it, and the copy last saved to its folder. Nothing reaches the disk on an edit. */
  const document = createWorkspaceDocument();
  /** The open workspace with its current document (the name `saved` is the folder's: a workspace that has one). */
  const saved = () => document.workspace();
  const [dspWorkspace, setDspWorkspace] = createSignal<SavedWorkspace>();
  const [card, setCard] = createSignal<string>();
  const [draftName, setDraftName] = createSignal(UNTITLED);
  const name = () => document.current()?.name ?? draftName();
  const setName = (next: string) =>
    document.root() ? document.edit((doc) => withName(doc, next)) : setDraftName(next);
  /** A start that failed and has an action for the user; any other failure is in the Log. */
  const [error, setError] = createSignal<WorkspaceFailure>();
  /** The work the open found in the working folder, offered by the notice strip. */
  const [recovered, setRecovered] = createSignal<WorkspaceRecoveryOffer>();
  /** Why the workspace just started cold, when that is worth a line in the notice strip. */
  const [coldNote, setColdNote] = createSignal<string>();
  const life = createLifecycle();
  const busy = () => options.jobs.busy('library') || options.jobs.busy('emulator');
  /** The running workspace job, for the progress text of the draft dialog. */
  const job = () => {
    const current = options.jobs.currentJob();
    return current && (current.group === 'library' || current.group === 'emulator') ? current : undefined;
  };
  const [draft, setDraft] = createSignal(false);
  const disabled = () => busy() || options.blocked();
  /** The digest of the live card when its workspace started: what "unchanged" means while no checkpoint exists yet. */
  let baseline: string | undefined;
  /** The document has changes the folder does not have (a changed card is asked separately). */
  const edited = () => document.changed();
  const isSlot = () => {
    const root = document.root();
    return root !== undefined && workspaces.isSlot(root);
  };

  /** The card being started: the checkpoint of its first boot (the defaults) is written before it is the workspace's card. */
  let booting: string | undefined;
  /** What the last working-folder write had: the same document and card need no second one. */
  /** The document a write to the folder last made current: not an edit. */
  let settled: WorkspaceDocument | undefined;
  let copied: { doc: WorkspaceDocument | undefined; digest: string | undefined } | undefined;

  /** One write of the latest document, as the request says (the Persister runs it as a job). */
  async function write(request: PersistRequest, job: JobHandle) {
    const root = document.root();
    const sent = document.current();
    if (!root || !sent) return;
    const mount = request.capture !== 'none' && sent.emulator ? (card() ?? booting) : undefined;
    if (request.target === 'working') {
      // the recovery copy: the saved folder does not change
      await host.saveRecovery(root, mount, sent);
      return;
    }
    const next = await (request.capture === 'snapshot' && mount
      ? host.save(root, mount, sent, { resume: true })
      : host.save(root, mount, sent));
    copied = undefined;
    settled = next.document;
    workspaces.note(next);
    if (mount && next.document.emulator) firmware.updateWorkspaceBuild(next.document.emulator.firmware.imageSha256);
    document.markSaved(next, sent);
    // what was saved is all there is: the recovery copy has nothing the folder lacks. An edit made while saving keeps it (the autosave
    // rewrites it from the edit).
    if (!isSlot() && !document.changed())
      await host.discardRecovery(sent.id).catch(logFailure('Deleting the recovery copy'));
    if (!request.quiet) note(job, mount ? 'Checkpoint saved.' : 'Workspace saved.');
  }
  /** The workspace job that is running (a step of an open, a close, a save): a write it makes goes inside it, not as a job of its own. */
  let inside: JobHandle | undefined;
  const persister = createPersister({
    write,
    job: async (request, label, work) => {
      if (inside && !request.background) {
        // asked by a step of the job that runs: its failure is that step's
        try {
          await work(inside);
          return 'done';
        } catch (e) {
          logFailure(`${label} failed`)(e);
          return 'failed';
        }
      }
      // a user's save does not start while a job holds the emulator; the autosave never runs beside another job
      if (disabled() || inside) return 'busy';
      return (await attempt(label, work)).outcome;
    },
  });
  /** What the page asks of a persist: the card's part follows what is mounted and whether the emulator runs. */
  function saveRequest(quiet: boolean): PersistRequest {
    const mount = document.current()?.emulator ? card() : undefined;
    const scope = saveScope({ mounted: !!mount, emulatorRunning: firmware.emulatorLoaded() });
    return {
      target: 'folder',
      capture: !scope.card ? 'none' : scope.resume ? 'snapshot' : 'overlay',
      quiet,
      background: false,
    };
  }
  // The host keeps the latest document and its place in memory: when this page cannot answer at quit, the host persists it.
  createEffect(() => {
    const doc = document.current();
    const root = document.root();
    void host.track(doc && root ? doc : null, doc && root ? root : null).catch(() => {});
  });

  /** The digest of the live card when it differs from the last checkpoint (before the first one, from the card as it started). */
  async function cardChange(): Promise<string | undefined> {
    const mount = card();
    const emulator = document.current()?.emulator;
    if (!mount || !emulator) return undefined;
    const digest = await host.digest(mount);
    return digest !== (emulator.card.checkpoint ?? baseline) ? digest : undefined;
  }
  /**
   * The unsaved slot keeps its card: it is persisted when the workspace is left, so leaving it needs no question; its document is written
   * with it. Leaving also saves the running state (`snapshot`), which pauses the emulator for a second or two; the autosave does not.
   */
  async function checkpointSlot(snapshot = false) {
    if (!isSlot()) return;
    const mount = card();
    if (!mount && !document.changed()) return;
    const capture = !mount ? 'none' : snapshot ? 'snapshot' : 'overlay';
    if (!(await persister.persist({ target: 'folder', capture, quiet: true, background: false })))
      throw new Error('The unsaved workspace could not be kept.');
  }
  /** Delete the working folder: the unsaved changes the user chose not to keep. */
  async function discardWorking() {
    const id = document.current()?.id;
    if (id) await host.discardRecovery(id).catch(logFailure('Deleting the recovery copy'));
  }
  /**
   * Leaving the open workspace (Close, Open, New, Quit): asks Save, Don't Save or Cancel when it has changes or a live card. Save leaves only when
   * it worked; Don't Save deletes the working folder.
   */
  async function mayLeave(action: LeaveAction): Promise<boolean> {
    const prompt = closePrompt(
      { mounted: !!card(), slot: isSlot(), changed: document.changed(), name: name() },
      action,
    );
    if (!prompt) return true;
    const choice = await options.decide(prompt);
    const saved = choice === 'save' && (await persister.persist(saveRequest(false)));
    const verdict = leaveVerdict(choice, saved);
    if (verdict.discardWorking) await discardWorking();
    return verdict.leave;
  }
  /** A new firmware replaces the unsaved slot: ask first when its card changed since its last checkpoint. */
  async function mayReplace() {
    if (card() && isSlot()) {
      return (
        !(await cardChange()) ||
        options.confirm('Replace this workspace? Unsaved card changes are lost.', 'Replace Workspace')
      );
    }
    return mayLeave('replace');
  }

  function accept(workspace: SavedWorkspace, switched = false) {
    batch(() => {
      document.open(workspace);
      if (switched) setDspWorkspace(workspace);
      setRecovered(undefined);
      setColdNote(undefined);
      setDraft(false);
      life.opened();
    });
    workspaces.note(workspace);
    offerRecovery(workspace);
  }

  /**
   * The open said the working folder holds work the saved folder lacks: offer it when it is newer, delete it when the folder was saved since.
   * The working document is read only if the user restores it.
   */
  function offerRecovery(workspace: SavedWorkspace) {
    if (workspaces.isSlot(workspace.root)) return;
    const verdict = recoveryOffer(workspace.recovery);
    if (verdict === 'offer') setRecovered(workspace.recovery);
    else if (verdict === 'discard') void host.discardRecovery(workspace.document.id).catch(() => {});
  }

  /** An error line in the Log for a failure that is not a job's own. */
  const logFailure = (text: string) => (e: unknown) =>
    options.logJob({
      group: 'library',
      level: 'error',
      text,
      detail: e instanceof Error ? e.message : String(e),
    });

  /** Run `task` as a library job: what came of it, and the failure when it failed (the Log has it). */
  async function attempt(
    label: string,
    task: (job: JobHandle) => Promise<void>,
  ): Promise<{ outcome: JobOutcome; failure?: unknown }> {
    try {
      await options.jobs.runJob(label, { group: 'library' }, async (job) => {
        inside = job;
        try {
          await task(job);
        } finally {
          inside = undefined;
        }
      });
      return { outcome: 'done' };
    } catch (e) {
      if (e instanceof JobBusyError) return { outcome: 'busy' };
      logFailure(`${label} failed`)(e);
      return { outcome: 'failed', failure: e };
    }
  }
  /** Run a workspace action as a library job. Returns the failure of the job, or nothing; a busy group runs nothing. */
  async function run(label: string, task: (job: JobHandle) => Promise<void>): Promise<unknown> {
    if (disabled()) return;
    setError(undefined);
    return (await attempt(label, task)).failure;
  }
  /** A line in the Log (through the job) and the status bar's last-event text. */
  function note(job: JobHandle, text: string) {
    job.note(text);
    options.announce(text);
  }

  /** A new workspace takes the app's default of restoring its checkpoint (the document's own after that). Not a fork: it keeps its original's. */
  const restoreDefault = () => (firmware.defaultRestore() ? {} : { restoreCheckpoint: false });

  async function detach() {
    const mount = card();
    baseline = undefined;
    if (mount) await firmware.closeWorkspace();
    setCard(undefined);
    if (mount) await host.release(mount);
    options.clearCapture();
  }

  async function open(root?: string) {
    await life.run('open', async () => {
      if (!(await mayLeave('open'))) return false;
      let opened = false;
      await run('Opening workspace', async () => {
        const path = root ?? (await host.pick('open'));
        if (!path) return;
        const workspace = await host.open(path);
        await checkpointSlot(true);
        await detach();
        accept(workspace, true);
        await selectDevice(workspace);
        opened = true;
      });
      return opened;
    });
  }

  /**
   * Opening selects the workspace's own target and writes nothing: a device workspace selects its port (one that is not there stays in the
   * document; the Log says so), an emulator workspace selects the emulator (it starts with Start).
   */
  async function selectDevice(workspace: SavedWorkspace) {
    const { target, hardware } = workspace.document;
    const label = target === 'hardware' && hardware ? hardware.port : 'the emulator';
    try {
      if (target === 'hardware' && hardware) {
        await moveTarget(() => options.selectTarget({ kind: 'midi', port: hardware.port }));
      } else if (target === 'emulator') {
        await moveTarget(() => options.selectEmulator());
      }
    } catch (e) {
      options.logJob({
        group: 'library',
        level: 'error',
        text: `Selecting ${label} failed`,
        detail: e instanceof Error ? e.message : String(e),
      });
    }
  }

  /** One step of a job: its text is the job's detail (status bar and Log) before the work starts, and its duration is logged after. */
  async function step<T>(job: JobHandle, text: string, work: () => Promise<T>): Promise<T> {
    job.progress(undefined, text);
    const began = Date.now();
    try {
      return await work();
    } finally {
      job.note(`${text.replace(/…$/, '')}: ${((Date.now() - began) / 1000).toFixed(1)} s`);
    }
  }

  async function start(opened: SavedWorkspace, job: JobHandle, replacement?: string) {
    // the document as the user has it now, not as it was when the action was asked for
    const latest = untrack(saved);
    const workspace = latest?.root === opened.root ? latest : opened;
    try {
      await bootCard(workspace, job, replacement);
    } catch (e) {
      setError(startFailure(e));
      throw e;
    }
  }

  async function bootCard(workspace: SavedWorkspace, job: JobHandle, replacement?: string) {
    // the card is built from the document as the user has it: the pin (runtime, DSP), the checkpoint and the saved running state
    const [mounted, mount, resumePair] = await step(job, 'Mounting card…', () =>
      host.mount(workspace.root, workspace.document, replacement),
    );
    const pin = emulatorOf(workspace.document).firmware;
    const moved = emulatorOf(mounted.document).firmware.path;
    if (moved !== pin.path) document.edit((doc) => withFirmwarePath(doc, moved));
    const origin = emulatorOf(workspace.document);
    booting = mount;
    try {
      await moveTarget(() => options.selectEmulator());
      if (
        !(await step(job, `Loading ${pin.path.split(/[\\/]/).pop() || pin.path}…`, () =>
          firmware.bootWorkspace({
            path: moved,
            card: mount,
            runtime: pin.runtime,
            dsp: pin.dsp,
            sourceSha256: pin.sha256,
            imageSha256: pin.imageSha256 ?? undefined,
            // the saved running state, when the document restores it: the controller takes it into its store if it matches the boot
            ...(resumePair && { resumePair }),
            // only a card the app built, with no checkpoint yet, is fresh: an imported one is the user's and gets no defaults
            fresh: origin.card.origin === 'built' && origin.card.checkpoint === null,
            preserve: () => host.preserve(mount),
            follow: workspaces.isSlot(workspace.root)
              ? async () => {
                  const followed = await host.refollow(workspace.root);
                  document.edit((doc) => withFollow(doc, followed.sha256, followed.device));
                  return { sourceSha256: followed.sha256 };
                }
              : undefined,
            resume: () => {
              const doc = document.current();
              return doc && resumeFacts(doc);
            },
            dropResume: async () => document.edit(withoutResume),
            checkpoint: async () => {
              await persister.persist({ target: 'folder', capture: 'overlay', quiet: true, background: false });
            },
            coldNotice: setColdNote,
          }),
        ))
      )
        throw new Error('Start failed. See the Log.');
    } catch (error) {
      await host.release(mount).catch(() => {});
      throw error;
    } finally {
      booting = undefined;
    }
    setCard(mount);
    baseline = await host.digest(mount).catch(() => undefined);
    note(job, 'Working card mounted. Save to write a checkpoint.');
  }

  /**
   * The Close step: ask when the workspace has changes, wait for the persists that run, keep the unsaved slot, and let go of the card and the
   * document. `after` is what the caller leaves in place (the dialog of a new workspace, or nothing).
   */
  async function closeWorkspace(action: LeaveAction, after: () => void) {
    await life.run('close', async () => {
      if (!(await mayLeave(action))) return false;
      await persister.idle();
      let closed = false;
      await run('Closing workspace', async () => {
        await checkpointSlot(true);
        await detach();
        batch(() => {
          document.close();
          life.closed();
          setDspWorkspace(undefined);
          setDraftName(UNTITLED);
          setRecovered(undefined);
          setColdNote(undefined);
          after();
        });
        closed = true;
      });
      return closed;
    });
  }

  /** An action that makes a workspace the open one, as a job and as the lifecycle's open step. */
  function opening(label: string, task: (job: JobHandle) => Promise<void>) {
    return life.run('open', async () => {
      await run(label, task);
      return true;
    });
  }

  async function saveAs() {
    await run('Saving workspace', async (job) => {
      const workspace = saved();
      const file = firmware.source()?.path;
      if (!workspace && (!file || !firmware.emulatorLoaded())) {
        setDraft(true);
        note(job, 'Boot firmware with its default card, or choose a card for a new workspace.');
        return;
      }
      const copyName = workspace ? `${name()} Copy` : name();
      const destination = await host.pick('save', copyName);
      if (!destination) return;
      const original = document.current()?.id;
      const wasSlot = isSlot();
      // after a persist that runs, and before any other: the copy is made from the latest document, so what is not saved yet goes with it
      const created = await persister.exclusive(() => {
        const doc = document.current();
        return host.create({
          destination,
          name: copyName,
          firmware: file ?? '',
          source: 'live',
          card: card(),
          fork: document.root(),
          // the copy is a new workspace: its id is new (the working folder is named by it), and the edits go with it
          ...(doc && { document: forkedDocument(doc, newWorkspaceId(), copyName) }),
          runtime: firmware.defaultRuntime(),
          dsp: firmware.defaultDsp(),
        });
      });
      if (!created) return;
      // A live fork has the same immutable base and the same working writes.
      // Keep playing. All subsequent saves go to the copy, not the original.
      accept(created, true);
      // the edits live in the copy now: the original's recovery copy has nothing the user wants back
      if (original && !wasSlot) void host.discardRecovery(original).catch(() => {});
      if (card()) {
        // the copy pins its build and the quit checkpoint is its own now, not the slot's
        firmware.setWorkspaceFollow(undefined);
        firmware.updateWorkspaceBuild(emulatorOf(created.document).firmware.imageSha256);
      }
      note(job, card() ? 'Card now saves to this copy. Earlier captures stay in the original.' : 'Saved.');
    });
  }

  /** A firmware (the command line, Choose file) makes a new unsaved workspace that replaces the slot. */
  async function newFromFirmware(input: { path: string; card?: string; runtime?: boolean }) {
    await workspaces.ready;
    const file = input.path.split(/[\\/]/).pop() || input.path;
    let started = false;
    await life.run('open', async () => {
      // one job from the first moment: the steps below can take seconds each, and the window shows which one it is on
      await run(`Opening ${file}`, async (job) => {
        if (!(await step(job, 'Checking the current workspace…', mayReplace))) return;
        // the new slot is built first: when that fails the old one stays, and so does the app's attachment to it
        const workspace = await step(job, 'Building card…', () =>
          host.createUnsaved({
            firmware: input.path,
            card: input.card,
            runtime: input.runtime ?? firmware.defaultRuntime(),
            dsp: firmware.defaultDsp(),
            ...restoreDefault(),
          }),
        );
        await step(job, 'Closing the previous workspace…', detach);
        accept(workspace, true);
        await start(workspace, job);
        started = true;
      });
      return started;
    });
    return started;
  }

  // The target the user selects while a workspace is open is the workspace's. A change the workspace makes itself (starting the emulator,
  // opening a device workspace) is the document's already.
  let moving = 0;
  async function moveTarget(change: () => Promise<void>) {
    moving++;
    try {
      await change();
    } finally {
      moving--;
    }
  }
  createEffect(
    on(
      () => [options.target.current(), options.target.device()] as const,
      ([target, deviceId]) => {
        const doc = untrack(document.current);
        if (!doc || moving > 0) return;
        const write = targetWrite(doc, target, deviceId);
        if (write) document.edit((current) => withTarget(current, write.kind, write.port));
      },
      { defer: true },
    ),
  );
  // A device connects while a workspace of its model is open: the document keeps what it shows (OS, runtime, image id). It is a fact, not an
  // edit: it does not mark the workspace changed and is written with the next save. Another model writes nothing; the Target menu says so
  // (`warning`).
  let reading = 0;
  const root = createMemo(() => document.root());
  createEffect(
    on(
      () => [options.target.current(), options.target.device(), root()] as const,
      async ([target, deviceId, root]) => {
        const attempt = ++reading;
        if (!root || target.kind !== 'midi' || !deviceId) return;
        if (modelWarning(untrack(document.current), deviceId)) return;
        const facts = await options.hardware.read().catch(() => undefined);
        const doc = untrack(document.current);
        if (!facts || attempt !== reading || untrack(document.root) !== root || !doc) return;
        const seen = lastSeenWrite(doc, facts, new Date());
        if (seen) document.edit((current) => withLastSeen(current, seen));
      },
      { defer: true },
    ),
  );
  // A few seconds after an edit and on a slow tick, the workspace is written where a crash loses little: the unsaved workspace to its slot, a
  // saved one to its working folder (its recovery copy; the saved folder changes only at Save). Not while a job holds the emulator.
  const stopAutosave = createAutosave({
    ready: () => !disabled() && life.isOpen(),
    edited: document.current,
    save: async (why) => {
      // what a Save or a slot write just made the document is not an edit
      if (why === 'edit' && document.current() === settled) return;
      const slot = isSlot();
      const digest = await cardChange();
      if (!document.changed() && !digest) return;
      const doc = document.current();
      const last = copied;
      if (!slot && last !== undefined && last.doc === doc && last.digest === digest) return;
      const done = await persister.persist({
        target: slot ? 'folder' : 'working',
        capture: card() ? 'overlay' : 'none',
        quiet: true,
        background: true,
      });
      copied = done && !slot ? { doc, digest } : undefined;
    },
  });
  if (getOwner()) onCleanup(stopAutosave);

  const warning = createMemo(() =>
    options.target.current().kind === 'midi' ? modelWarning(document.current(), options.target.device()) : undefined,
  );

  const api = {
    saved,
    dspWorkspace,
    card,
    name,
    setName,
    recent: workspaces.recent,
    busy,
    job,
    error,
    draft,
    /** The document has changes the folder does not have (a changed card is asked separately). What a device showed is not one. */
    edited,
    /**
     * The app is asked to close or quit: whether it may now. The unsaved workspace is persisted to the slot with its running state, with no
     * question; a saved workspace with changes or a live card asks Save, Don't Save or Cancel (Don't Save deletes the working folder).
     */
    quit: async (): Promise<boolean> => {
      await persister.idle();
      if (!document.root()) return true;
      if (isSlot()) {
        // a slot that cannot be written is kept by the host's own fallback at quit
        await checkpointSlot(true).catch(logFailure('Saving the unsaved workspace failed'));
        return true;
      }
      return mayLeave('quit');
    },
    /** The work found in the working folder when the workspace was opened, if it is worth offering (the notice strip offers it). */
    recovered,
    /** Why the workspace just started cold, if that is worth a line (the notice strip shows it). */
    coldNote,
    dismissColdNote: () => setColdNote(undefined),
    disabled,
    open,
    saveAs,
    /** The workspace a capture belongs to: on the emulator with its working card; on hardware just the workspace and the target (no checkpoint). */
    captureContext: (target: 'emulator' | 'hardware') => {
      const workspace = saved()?.document;
      if (!workspace) return undefined;
      if (target === 'hardware') return { id: workspace.id, saved_checkpoint: null, working_card: false, target };
      return card()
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
    /** The Target menu's detail of the device: what the workspace saw on it last. */
    hardwareDetail: () => lastSeenText(saved()?.document.hardware?.lastSeen),
    /** Whether the open workspace restores its checkpoint on open; none without an emulator section. */
    restoreCheckpoint: () => saved()?.document.emulator?.restoreCheckpoint,
    setRestoreCheckpoint: async (restore: boolean) => document.edit((doc) => withRestoreCheckpoint(doc, restore)),
    /** Leave the new-workspace dialog without choosing: no workspace stays open. */
    dismissDraft: () => setDraft(false),
    /** Dismiss the notice strip's error. */
    dismissError: () => setError(undefined),
    /** Restore Unsaved Changes: the recovery copy's document becomes the current one (a change to Save); a mounted card restarts on its card. */
    restoreRecovery: () =>
      run('Restoring unsaved changes', async (job) => {
        const workspace = saved();
        if (!workspace || !recovered()) return;
        const restored = await host.restoreRecovery(workspace.root, workspace.document.id);
        setRecovered(undefined);
        document.edit(() => restored);
        if (card()) {
          await detach();
          await start(untrack(saved) ?? workspace, job);
        }
      }),
    /** Discard the recovery copy offered on open. */
    discardRecovery: async () => {
      const id = saved()?.document.id;
      setRecovered(undefined);
      if (id) await host.discardRecovery(id).catch(() => {});
    },
    newWorkspace: async () => {
      // no workspace: the dialog; one that opens or closes: refused
      if (life.state() === 'closed') return void batch(() => (setDraftName(UNTITLED), setDraft(true)));
      await closeWorkspace('open', () => setDraft(true));
    },
    create: (source: 'image' | 'folder') =>
      opening('Building card', async (job) => {
        const path = await options.pickFirmware(firmware.source()?.path ?? null);
        if (!path) return;
        const input = await host.pick(source);
        if (!input) return;
        const destination = await host.pick('save', name());
        if (!destination) return;
        const next = await host.create({
          destination,
          name: name(),
          source,
          firmware: path,
          card: input,
          runtime: firmware.defaultRuntime(),
          dsp: firmware.defaultDsp(),
          ...restoreDefault(),
        });
        accept(next, true);
        note(job, 'Saved.');
      }),
    /**
     * A new workspace for the device on `port` (the draft dialog's Hardware kind): its model is the identified device's. A folder of its own
     * (`saveTo` folder), or the unsaved slot. The device's OS and runtime are written once the workspace is open (`last seen`).
     */
    createHardware: (port: string, saveTo: 'folder' | 'slot') =>
      opening('Creating hardware workspace', async (job) => {
        const facts = await step(job, 'Identifying the device…', () => options.hardware.read(port));
        let next: SavedWorkspace;
        if (saveTo === 'folder') {
          const destination = await host.pick('save', name());
          if (!destination) return;
          next = await host.createHardware(destination, name(), facts.model, port);
        } else {
          next = await host.createUnsavedHardware(facts.model, port);
        }
        accept(next, true);
        note(job, saveTo === 'folder' ? 'Saved.' : 'Workspace created.');
      }),
    /**
     * Set Up Emulator…: choose a firmware, build its card into the open workspace (default modules go on it) and switch to the emulator.
     * The section is an edit: the card is in the folder, the document has it after Save (a card built and not saved is an orphan).
     */
    setUpEmulator: () =>
      run('Setting up emulator', async (job) => {
        const workspace = saved();
        if (!workspace || workspace.document.emulator || card()) return;
        const path = await options.pickFirmware(firmware.source()?.path ?? null);
        if (!path) return;
        const emulator = await step(job, 'Building card…', () =>
          host.addEmulator(workspace.root, path, firmware.defaultRuntime(), firmware.defaultDsp()),
        );
        document.edit((doc) => withEmulator(doc, emulator));
        if (!firmware.defaultRestore()) document.edit((doc) => withRestoreCheckpoint(doc, false));
        await start(untrack(saved) ?? workspace, job);
        document.edit((doc) => withTarget(doc, 'emulator'));
      }),
    save: async () => {
      if (!saved()) return saveAs();
      if (!life.isOpen()) return;
      // Save writes the document whatever the target, in one persist with the card. With a card it also writes the card, and the running
      // state when the emulator runs and the runtime is one the emulator can save. A persist that runs already takes this one as its
      // follow-up. The Persister runs it as a job, deletes the recovery copy when nothing is left unsaved, and the Log has a failure.
      await persister.persist(saveRequest(false));
    },
    /** The DSP selection is an edit; a report folder is copied into the workspace folder first and its name goes into the document. */
    saveDsp: async (module: string, source?: DspReportSource) => {
      const root = document.root();
      if (!root || disabled()) return;
      if (!validModuleId(module)) throw new Error('Choose a lowercase module ID in author/name form.');
      if (!source) return document.edit((doc) => withDspModule(doc, module));
      const failure = await run('Saving DSP', async (job) => {
        const folder = await host.copyDspReport(root, module, source);
        document.edit((doc) => withDspModule(doc, module, folder));
        note(job, 'DSP report copied into the workspace. Save to keep the selection.');
      });
      if (failure) throw failure instanceof Error ? failure : new Error(String(failure));
    },
    start: () =>
      run('Starting emulator', async (job) => {
        const workspace = saved();
        if (workspace?.document.emulator && !card()) await start(workspace, job);
      }),
    locate: () =>
      run('Starting emulator', async (job) => {
        const workspace = saved();
        const emulator = workspace?.document.emulator;
        if (!workspace || !emulator || card()) return;
        const path = await options.pickFirmware(emulator.firmware.path);
        if (path) await start(workspace, job, path);
      }),
    revert: async () => {
      const workspace = saved();
      if (
        !workspace?.document.emulator ||
        !card() ||
        !(await options.confirm('Revert to the checkpoint? Card changes are lost.', 'Revert'))
      )
        return;
      return run('Reverting to checkpoint', async (job) => {
        await detach();
        await start(workspace, job);
      });
    },
    close: async () => {
      await closeWorkspace('close', () => {
        workspaces.clearLast();
        setDraft(false);
      });
    },
    newFromFirmware,
    /** The runtime tick with a workspace open: the document has the choice (saved with the next save) and the workspace restarts on it. */
    setRuntime: async (on: boolean) => {
      if (!document.root() || !card()) return;
      await run('Restarting emulator', async () => {
        document.edit((doc) => withRuntime(doc, on));
        await firmware.setWorkspaceRuntime(on);
      });
    },
    /** The DSP tick with a workspace open: the document has the choice (saved with the next save) and the workspace restarts on it. */
    setDsp: async (on: boolean) => {
      if (!document.root() || !card()) return;
      await run('Restarting emulator', async () => {
        document.edit((doc) => withDsp(doc, on));
        await firmware.setWorkspaceDsp(on);
      });
    },
    /** What the app does at its start (`startupPlan`). */
    startup: async (launch: Pick<EmuLaunch, 'syx' | 'card' | 'runtime'>, loadOnStart: boolean) => {
      await workspaces.ready;
      const plan = startupPlan(
        launch,
        { loadOnStart },
        launch.syx || !loadOnStart ? undefined : await workspaces.loadLast(),
      );
      if (plan.kind === 'new-unsaved') {
        await newFromFirmware({ path: plan.firmware, card: plan.card, runtime: plan.runtime });
      } else if (plan.kind === 'open') {
        await life.run('open', async () => {
          await run('Starting emulator', async (job) => {
            accept(plan.workspace, true);
            await start(plan.workspace, job);
          });
          return true;
        });
      } else if (plan.kind === 'select-device') {
        await life.run('open', async () => {
          await run('Opening workspace', async () => {
            accept(plan.workspace, true);
            await moveTarget(() => options.selectTarget(plan.target));
          });
          return true;
        });
      }
    },
    attach: () =>
      run('Attaching file', async (job) => {
        const workspace = saved();
        if (!workspace) return;
        const path = await host.pick('attachment');
        if (path) {
          const entry = await host.attach(workspace.root, path, targetKindOf(options.target.current()));
          document.edit((doc) => withAttachment(doc, entry));
          note(job, 'Attachment copied into the workspace folder. Save to keep it in the workspace.');
        }
      }),
    revealFirmware: () =>
      run('Showing firmware', async () => {
        const workspace = saved();
        if (workspace) await host.revealFirmware(workspace.root);
      }),
    openAttachment: (item: WorkspaceDocument['attachments'][number]) =>
      run('Opening attachment', async () => {
        const workspace = saved();
        if (!workspace) return;
        if (item.kind === 'capture') {
          await options.openCapture({ name: item.name, text: () => host.readCapture(workspace.root, item.path) });
        } else await host.openAttachment(workspace.root, item.path);
      }),
  };
  return api;
}
