import { batch, createEffect, createSignal, getOwner, on, onCleanup, untrack } from 'solid-js';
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

const UNTITLED = 'Untitled Workspace';

export function createWorkspace(options: {
  host: WorkspaceHost;
  pickFirmware(start: string | null): Promise<string | null>;
  firmware: {
    source(): { path: string } | undefined;
    emulatorLoaded(): boolean;
    defaultRuntime(): boolean;
    defaultDsp(): boolean;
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
  const dirty = () => !!card() || name() !== (saved()?.document.name ?? UNTITLED);
  const isSlot = () => {
    const root = saved()?.root;
    return root !== undefined && workspaces.isSlot(root);
  };
  /** Whether the live card differs from the last checkpoint (before the first one, from the card as it started). */
  async function changed() {
    const workspace = saved();
    const mount = card();
    if (!workspace || !mount) return false;
    return (await host.digest(mount)) !== (emulatorOf(workspace.document).card.checkpoint ?? baseline);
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
    if (!card() && !dirty()) return true;
    if (isSlot() && card()) return true;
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
    });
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
      const workspace = await step(job, 'Building card…', () =>
        host.createUnsaved({
          firmware: input.path,
          card: input.card,
          runtime: input.runtime ?? firmware.defaultRuntime(),
          dsp: firmware.defaultDsp(),
        }),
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
  createEffect(
    on(
      () => [options.target.current(), options.target.device()] as const,
      ([target, deviceId]) => {
        const workspace = untrack(saved);
        if (!workspace || moving > 0) return;
        const { document } = workspace;
        // A device target is written once its id is known; until then the previous one stays (this runs again when the id arrives).
        if (target.kind === 'midi' && !deviceId) return;
        const next = target.kind === 'midi' ? 'hardware' : 'emulator';
        const port = target.kind === 'midi' ? target.port : undefined;
        if (next === document.target && (port === undefined || port === document.hardware?.port)) return;
        void host
          .setTarget(workspace.root, next, port)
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
  // The unsaved workspace is checkpointed now and then, so a crash loses little. Not while a job holds the emulator or the workspace is busy.
  const stopAutosave = createAutosave({
    ready: () => !disabled() && isSlot() && !!card(),
    save: async () => {
      if (await changed()) await checkpointSlot();
    },
  });
  if (getOwner()) onCleanup(stopAutosave);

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
    edited: () => name() !== (saved()?.document.name ?? UNTITLED),
    disabled,
    open,
    saveAs,
    captureContext: () => {
      const workspace = saved()?.document;
      return card() && workspace
        ? { id: workspace.id, saved_checkpoint: workspace.emulator?.card.checkpoint ?? null, working_card: true }
        : undefined;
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
        const next = await host.create({
          destination,
          name: name(),
          source,
          firmware: path,
          card: input,
          runtime: firmware.defaultRuntime(),
          dsp: firmware.defaultDsp(),
        });
        accept(next, true);
        note(job, 'Saved.');
      }),
    save: () => {
      const workspace = saved();
      if (!workspace) return saveAs();
      const mount = card();
      return run(mount ? 'Saving checkpoint' : 'Saving workspace', async (job) => {
        // Save also saves the running state of the pair, when the runtime is one the emulator can save
        const next = await (mount
          ? host.save(workspace.root, mount, name(), { resume: true })
          : host.save(workspace.root, mount, name()));
        accept(next);
        if (mount) firmware.updateWorkspaceBuild(emulatorOf(next.document).firmware.imageSha256);
        note(job, mount ? 'Checkpoint saved.' : 'Workspace saved.');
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
        if (workspace && !card()) await start(workspace, job);
      }),
    locate: () =>
      run('Starting emulator', async (job) => {
        const workspace = saved();
        if (!workspace || card()) return;
        const path = await options.pickFirmware(emulatorOf(workspace.document).firmware.path);
        if (path) await start(workspace, job, path);
      }),
    revert: async () => {
      const workspace = saved();
      if (
        !workspace ||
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
          const next = await host.attach(workspace.root, path);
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
