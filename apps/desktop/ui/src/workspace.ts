import { batch, createEffect, createMemo, createSignal, getOwner, on, onCleanup, untrack } from 'solid-js';
import type {
  DspReportSource,
  SavedWorkspace,
  WorkspaceDocument,
  WorkspaceHost,
} from '@digi/workbench-core/host/workspace.ts';
import { emulatorOf } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { WorkspaceBoot } from './emulator/firmware';
import { resumeFacts } from './emulator/resume';
import { startupPlan } from './startup-plan';
import { createAutosave } from './workspace-autosave';
import type { Workspaces } from './workspaces';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import { JobBusyError, type JobHandle, type JobLogger, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import { startFailure, type WorkspaceFailure } from './workspace-failure';
import {
  closeAsks,
  lastSeenText,
  lastSeenWrite,
  modelWarning,
  saveScope,
  targetKindOf,
  targetWrite,
  type HardwareFacts,
} from './workspace-decisions';

const UNTITLED = 'Untitled Workspace';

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
  blocked(): boolean;
  openCapture(file: Pick<File, 'name' | 'text'>): Promise<void>;
  clearCapture(): void;
}) {
  const { host, firmware, workspaces } = options;
  const [saved, setSaved] = createSignal<SavedWorkspace>();
  const [dspWorkspace, setDspWorkspace] = createSignal<SavedWorkspace>();
  const [card, setCard] = createSignal<string>();
  const [name, setName] = createSignal(UNTITLED);
  /** A start that failed and has an action for the user; any other failure is in the Log. */
  const [error, setError] = createSignal<WorkspaceFailure>();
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
  const edited = () => name() !== (saved()?.document.name ?? UNTITLED);
  const dirty = () => !!card() || edited();
  const isSlot = () => {
    const root = saved()?.root;
    return root !== undefined && workspaces.isSlot(root);
  };
  /** Whether the live card differs from the last checkpoint (before the first one, from the card as it started). */
  async function changed() {
    const workspace = saved();
    const mount = card();
    const emulator = workspace?.document.emulator;
    if (!workspace || !mount || !emulator) return false;
    return (await host.digest(mount)) !== (emulator.card.checkpoint ?? baseline);
  }
  /**
   * The unsaved slot keeps its card: it is checkpointed when the workspace is left, so leaving it needs no question. Leaving also saves the
   * running state (`resume`), which pauses the emulator for a second or two; the autosave does not.
   */
  async function checkpointSlot(resume = false) {
    const workspace = saved();
    const mount = card();
    if (workspace && mount && isSlot()) {
      const next = await (resume
        ? host.save(workspace.root, mount, name(), { resume: true })
        : host.save(workspace.root, mount, name()));
      accept(next);
      firmware.updateWorkspaceBuild(emulatorOf(next.document).firmware.imageSha256);
    }
  }
  async function mayDiscard() {
    if (!closeAsks({ mounted: !!card(), slot: isSlot(), nameEdited: edited() })) return true;
    return options.confirm('Close the workspace? Changes since the last checkpoint are lost.', 'Discard Changes');
  }
  /** A new firmware replaces the unsaved slot: ask first when its card changed since its last checkpoint. */
  async function mayReplace() {
    const workspace = saved();
    const mount = card();
    if (workspace && mount && isSlot()) {
      return (
        !(await changed()) ||
        options.confirm('Replace this workspace? Unsaved card changes are lost.', 'Replace Workspace')
      );
    }
    return mayDiscard();
  }

  function accept(workspace: SavedWorkspace, switched = false) {
    const { document } = workspace;
    batch(() => {
      setSaved(workspace);
      if (switched) setDspWorkspace(workspace);
      setName(document.name);
      setDraft(false);
    });
    workspaces.note(workspace);
  }

  /** Run a workspace action as a library job. Returns the failure of the job, or nothing; a busy group runs nothing. */
  async function run(label: string, task: (job: JobHandle) => Promise<void>): Promise<unknown> {
    if (disabled()) return;
    setError(undefined);
    try {
      await options.jobs.runJob(label, { group: 'library' }, task);
    } catch (e) {
      if (e instanceof JobBusyError) return;
      options.logJob({
        group: 'library',
        level: 'error',
        text: `${label} failed`,
        detail: e instanceof Error ? e.message : String(e),
      });
      return e;
    }
  }
  /** A line in the Log (through the job) and the status bar's last-event text. */
  function note(job: JobHandle, text: string) {
    job.note(text);
    options.announce(text);
  }

  /** A new workspace takes the app's default of restoring its checkpoint (the document's own after that). Not a fork: it keeps its original's. */
  async function withDefaults(workspace: SavedWorkspace): Promise<SavedWorkspace> {
    if (!workspace.document.emulator || firmware.defaultRestore()) return workspace;
    return host.setRestoreCheckpoint(workspace.root, false);
  }

  async function detach() {
    const mount = card();
    baseline = undefined;
    if (mount) await firmware.closeWorkspace();
    setCard(undefined);
    void host.track(null, null).catch(() => {});
    if (mount) await host.release(mount);
    options.clearCapture();
  }

  async function open(root?: string) {
    if (!(await mayDiscard())) return;
    await run('Opening workspace', async () => {
      const path = root ?? (await host.pick('open'));
      if (!path) return;
      const workspace = await host.open(path);
      await checkpointSlot(true);
      await detach();
      accept(workspace, true);
      await selectDevice(workspace);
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

  async function start(workspace: SavedWorkspace, job: JobHandle, replacement?: string) {
    try {
      await bootCard(workspace, job, replacement);
    } catch (e) {
      setError(startFailure(e));
      throw e;
    }
  }

  async function bootCard(workspace: SavedWorkspace, job: JobHandle, replacement?: string) {
    const [next, mount] = await step(job, 'Mounting card…', () => host.mount(workspace.root, replacement));
    const pin = emulatorOf(next.document).firmware;
    // a card without a checkpoint is fresh: the defaults go on it once, then it is checkpointed (the next open has a used card)
    let latest = next;
    try {
      await moveTarget(() => options.selectEmulator());
      if (
        !(await step(job, `Loading ${pin.path.split(/[\\/]/).pop() || pin.path}…`, () =>
          firmware.bootWorkspace({
            path: pin.path,
            card: mount,
            runtime: pin.runtime,
            dsp: pin.dsp,
            sourceSha256: pin.sha256,
            imageSha256: pin.imageSha256 ?? undefined,
            // only a card the app built, with no checkpoint yet, is fresh: an imported one is the user's and gets no defaults
            fresh:
              emulatorOf(next.document).card.origin === 'built' && emulatorOf(next.document).card.checkpoint === null,
            preserve: () => host.preserve(mount),
            follow: workspaces.isSlot(next.root)
              ? async () => {
                  const followed = await host.refollow(next.root);
                  accept(followed);
                  return { sourceSha256: emulatorOf(followed.document).firmware.sha256 };
                }
              : undefined,
            resume: () => {
              const document = saved()?.document;
              return document && resumeFacts(document);
            },
            dropResume: async () => {
              latest = await host.clearResume(next.root);
              accept(latest);
            },
            checkpoint: async () => {
              latest = await host.save(next.root, mount, name());
              accept(latest);
              firmware.updateWorkspaceBuild(emulatorOf(latest.document).firmware.imageSha256);
            },
          }),
        ))
      )
        throw new Error('Start failed. See the Log.');
    } catch (error) {
      await host.release(mount).catch(() => {});
      throw error;
    }
    accept(latest);
    setCard(mount);
    baseline = await host.digest(mount).catch(() => undefined);
    void host
      .track(workspaces.isSlot(latest.root) ? latest.root : null, workspaces.isSlot(latest.root) ? mount : null)
      .catch(() => {});
    note(job, 'Working card mounted. Save to write a checkpoint.');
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
      const created = await host.create({
        destination,
        name: copyName,
        firmware: file ?? '',
        source: 'live',
        card: card(),
        fork: workspace?.root,
        runtime: firmware.defaultRuntime(),
        dsp: firmware.defaultDsp(),
      });
      // A live fork has the same immutable base and the same working writes.
      // Keep playing. All subsequent saves go to the copy, not the original.
      accept(created, true);
      if (card()) {
        // the copy pins its build and the quit checkpoint is its own now, not the slot's
        firmware.setWorkspaceFollow(undefined);
        void host.track(null, null).catch(() => {});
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
    // one job from the first moment: the steps below can take seconds each, and the window shows which one it is on
    await run(`Opening ${file}`, async (job) => {
      if (!(await step(job, 'Checking the current workspace…', mayReplace))) return;
      // the new slot is built first: when that fails the old one stays, and so does the app's attachment to it
      const workspace = await step(job, 'Building card…', async () =>
        withDefaults(
          await host.createUnsaved({
            firmware: input.path,
            card: input.card,
            runtime: input.runtime ?? firmware.defaultRuntime(),
            dsp: firmware.defaultDsp(),
          }),
        ),
      );
      await step(job, 'Closing the previous workspace…', detach);
      accept(workspace, true);
      await start(workspace, job);
      started = true;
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
  /** The write of the last target change, so the last-seen read after it finds the section it made. */
  let targetWritten: Promise<unknown> = Promise.resolve();
  createEffect(
    on(
      () => [options.target.current(), options.target.device()] as const,
      ([target, deviceId]) => {
        const workspace = untrack(saved);
        if (!workspace || moving > 0) return;
        const write = targetWrite(workspace.document, target, deviceId);
        if (!write) return;
        targetWritten = host
          .setTarget(workspace.root, write.kind, write.port)
          .then((updated) => {
            if (untrack(saved)?.root === updated.root) setSaved(updated);
          })
          .catch((e) =>
            options.logJob({
              group: 'library',
              level: 'error',
              text: 'Saving the workspace target failed',
              detail: e instanceof Error ? e.message : String(e),
            }),
          );
      },
      { defer: true },
    ),
  );
  // A device connects while a workspace of its model is open: the document keeps what it shows (OS, runtime, image id). Another model writes
  // nothing; the Target menu says so (`warning`).
  let reading = 0;
  const root = createMemo(() => saved()?.root);
  createEffect(
    on(
      () => [options.target.current(), options.target.device(), root()] as const,
      async ([target, deviceId, root]) => {
        const attempt = ++reading;
        if (!root || target.kind !== 'midi' || !deviceId) return;
        if (modelWarning(untrack(saved)?.document, deviceId)) return;
        await targetWritten;
        const facts = await options.hardware.read().catch(() => undefined);
        const workspace = untrack(saved);
        if (!facts || attempt !== reading || workspace?.root !== root) return;
        const seen = lastSeenWrite(workspace.document, facts, new Date());
        if (!seen) return;
        try {
          const updated = await host.setLastSeen(root, seen);
          if (untrack(saved)?.root === root) setSaved(updated);
        } catch (e) {
          options.logJob({
            group: 'library',
            level: 'error',
            text: 'Saving what the device shows failed',
            detail: e instanceof Error ? e.message : String(e),
          });
        }
      },
      { defer: true },
    ),
  );
  // The unsaved workspace is checkpointed now and then, so a crash loses little. Not while a job holds the emulator or the workspace is busy.
  const stopAutosave = createAutosave({
    ready: () => !disabled() && isSlot() && !!card(),
    save: async () => {
      if (await changed()) await checkpointSlot();
    },
  });
  if (getOwner()) onCleanup(stopAutosave);

  const warning = createMemo(() =>
    options.target.current().kind === 'midi' ? modelWarning(saved()?.document, options.target.device()) : undefined,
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
    dirty,
    /** The name differs from the saved one (unsaved changes the app can see without reading the card). */
    edited,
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
    setRestoreCheckpoint: async (restore: boolean) => {
      const workspace = saved();
      if (!workspace?.document.emulator) return;
      const next = await host.setRestoreCheckpoint(workspace.root, restore);
      if (untrack(saved)?.root === next.root) setSaved(next);
    },
    /** Leave the new-workspace dialog without choosing: no workspace stays open. */
    dismissDraft: () => setDraft(false),
    /** Dismiss the notice strip's error. */
    dismissError: () => setError(undefined),
    newWorkspace: async () => {
      if (!(await mayDiscard())) return;
      return run('Closing workspace', async () => {
        await checkpointSlot(true);
        await detach();
        setSaved(undefined);
        setDspWorkspace(undefined);
        setName(UNTITLED);
        setDraft(true);
      });
    },
    create: (source: 'image' | 'folder') =>
      run('Building card', async (job) => {
        const path = await options.pickFirmware(firmware.source()?.path ?? null);
        if (!path) return;
        const input = await host.pick(source);
        if (!input) return;
        const destination = await host.pick('save', name());
        if (!destination) return;
        const next = await withDefaults(
          await host.create({
            destination,
            name: name(),
            source,
            firmware: path,
            card: input,
            runtime: firmware.defaultRuntime(),
            dsp: firmware.defaultDsp(),
          }),
        );
        accept(next, true);
        note(job, 'Saved.');
      }),
    /**
     * A new workspace for the device on `port` (the draft dialog's Hardware kind): its model is the identified device's. A folder of its own
     * (`saveTo` folder), or the unsaved slot. The device's OS and runtime are written once the workspace is open (`last seen`).
     */
    createHardware: (port: string, saveTo: 'folder' | 'slot') =>
      run('Creating hardware workspace', async (job) => {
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
    /** Set Up Emulator…: choose a firmware, build its card into the open workspace (default modules go on it) and switch to the emulator. */
    setUpEmulator: () =>
      run('Setting up emulator', async (job) => {
        const workspace = saved();
        if (!workspace || workspace.document.emulator || card()) return;
        const path = await options.pickFirmware(firmware.source()?.path ?? null);
        if (!path) return;
        const added = await step(job, 'Building card…', async () =>
          withDefaults(await host.addEmulator(workspace.root, path, firmware.defaultRuntime(), firmware.defaultDsp())),
        );
        accept(added);
        await start(added, job);
        const switched = await host.setTarget(added.root, 'emulator');
        if (untrack(saved)?.root === switched.root) setSaved(switched);
      }),
    save: () => {
      const workspace = saved();
      if (!workspace) return saveAs();
      const mount = workspace.document.emulator ? card() : undefined;
      const scope = saveScope({ mounted: !!mount, emulatorRunning: firmware.emulatorLoaded() });
      return run(scope.card ? 'Saving checkpoint' : 'Saving workspace', async (job) => {
        // Save writes the document whatever the target. With a card it also writes the card, and the running state when the emulator
        // runs and the runtime is one the emulator can save.
        const next = await (scope.card
          ? scope.resume
            ? host.save(workspace.root, mount, name(), { resume: true })
            : host.save(workspace.root, mount, name())
          : host.save(workspace.root, undefined, name()));
        accept(next);
        if (scope.card && next.document.emulator)
          firmware.updateWorkspaceBuild(next.document.emulator.firmware.imageSha256);
        note(job, scope.card ? 'Checkpoint saved.' : 'Workspace saved.');
      });
    },
    saveDsp: async (module: string, source?: DspReportSource) => {
      const root = saved()?.root;
      if (!root || disabled()) return;
      const failure = await run('Saving DSP', async (job) => {
        const next = await host.saveDsp(root, module, source);
        setSaved(next);
        note(job, source ? 'DSP report saved.' : 'DSP selection saved.');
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
      if (!(await mayDiscard())) return;
      return run('Closing workspace', async () => {
        await checkpointSlot(true);
        await detach();
        workspaces.clearLast();
        setSaved(undefined);
        setDspWorkspace(undefined);
        setName(UNTITLED);
        setDraft(false);
      });
    },
    newFromFirmware,
    /** The runtime tick with a workspace open: the document keeps the choice and the workspace restarts on it. */
    setRuntime: async (on: boolean) => {
      const workspace = saved();
      if (!workspace || !card()) return;
      await run('Restarting emulator', async () => {
        setSaved(await host.setRuntime(workspace.root, on));
        await firmware.setWorkspaceRuntime(on);
      });
    },
    /** The DSP tick with a workspace open: the document keeps the choice and the workspace restarts on it. */
    setDsp: async (on: boolean) => {
      const workspace = saved();
      if (!workspace || !card()) return;
      await run('Restarting emulator', async () => {
        setSaved(await host.setDsp(workspace.root, on));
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
        await run('Starting emulator', async (job) => {
          accept(plan.workspace, true);
          await start(plan.workspace, job);
        });
      } else if (plan.kind === 'select-device') {
        await run('Opening workspace', async () => {
          accept(plan.workspace, true);
          await moveTarget(() => options.selectTarget(plan.target));
        });
      }
    },
    attach: () =>
      run('Attaching file', async (job) => {
        const workspace = saved();
        if (!workspace) return;
        const path = await host.pick('attachment');
        if (path) {
          const next = await host.attach(workspace.root, path, targetKindOf(options.target.current()));
          setSaved(next);
          note(job, 'Attachment copied into the workspace folder.');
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
