import { batch, createEffect, createSignal, getOwner, on, onCleanup, untrack } from 'solid-js';
import type {
  DspReportSource,
  SavedWorkspace,
  WorkspaceDocument,
  WorkspaceHost,
  WorkspaceTarget,
} from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { WorkspaceBoot } from './emulator/firmware';
import { resumable, resumeFacts } from './emulator/resume';
import { startupPlan } from './startup-plan';
import { createAutosave } from './workspace-autosave';
import type { Workspaces } from './workspaces';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import { JobBusyError, type JobHandle, type JobsApp } from '@digi/workbench-core/jobs/jobs.ts';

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
  /** The app's jobs: Choose file runs as one visible job with a step text and a Log line per step. */
  jobs: Pick<JobsApp, 'runJob'>;
  selectEmulator(): Promise<void>;
  selectTarget(target: Target): Promise<void>;
  /** The app's selected target, and the device id on its MIDI port when that is known (the document keeps both). */
  target: { current(): Target; device(): string | undefined };
  /** Asks in the app's own UI (no browser dialog). */
  confirm(message: string): Promise<boolean>;
  blocked(): boolean;
  openCapture(file: Pick<File, 'name' | 'text'>): Promise<void>;
  clearCapture(): void;
}) {
  const { host, firmware, workspaces } = options;
  const [saved, setSaved] = createSignal<SavedWorkspace>();
  const [dspWorkspace, setDspWorkspace] = createSignal<SavedWorkspace>();
  const [card, setCard] = createSignal<string>();
  const [name, setName] = createSignal(UNTITLED);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [note, setNote] = createSignal('');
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
    return (await host.digest(mount)) !== (workspace.document.checkpoint ?? baseline);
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
      firmware.updateWorkspaceBuild(next.document.firmware.imageSha256);
    }
  }
  async function mayDiscard() {
    if (!card() && !dirty()) return true;
    if (isSlot() && card()) return true;
    return options.confirm('Close this workspace and discard any changes since the last checkpoint?');
  }
  /** A new firmware replaces the unsaved slot: ask first when its card changed since its last checkpoint. */
  async function mayReplace() {
    const workspace = saved();
    const mount = card();
    if (workspace && mount && isSlot()) {
      return (
        !(await changed()) ||
        options.confirm('Replace the unsaved workspace? Its card changed since the last checkpoint.')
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

  async function run(task: () => Promise<void>) {
    if (disabled()) return;
    setBusy(true);
    setError('');
    setNote('');
    try {
      await task();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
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
    await run(async () => {
      const path = root ?? (await host.pick('open'));
      if (!path) return;
      const workspace = await host.open(path);
      await checkpointSlot(true);
      await detach();
      accept(workspace, true);
    });
  }

  /** One step of a job: its text is the job's detail (status bar and Log) before the work starts, and its duration is logged after. */
  async function step<T>(job: JobHandle | undefined, text: string, work: () => Promise<T>): Promise<T> {
    if (!job) return work();
    job.progress(undefined, text);
    const began = Date.now();
    try {
      return await work();
    } finally {
      job.note(`${text.replace(/…$/, '')}: ${((Date.now() - began) / 1000).toFixed(1)} s`);
    }
  }

  async function start(workspace: SavedWorkspace, replacement?: string, job?: JobHandle) {
    const [next, mount] = await step(job, 'Mounting card…', () => host.mount(workspace.root, replacement));
    const pin = next.document.firmware;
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
            fresh: next.document.origin === 'built' && next.document.checkpoint === null,
            preserve: () => host.preserve(mount),
            follow: workspaces.isSlot(next.root)
              ? async () => {
                  const followed = await host.refollow(next.root);
                  accept(followed);
                  return { sourceSha256: followed.document.firmware.sha256 };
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
              firmware.updateWorkspaceBuild(latest.document.firmware.imageSha256);
            },
          }),
        ))
      )
        throw new Error('Could not start the workspace. See the emulator or Log for details.');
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
    setNote('Working card mounted. Save to write a checkpoint.');
  }

  async function saveAs() {
    await run(async () => {
      const workspace = saved();
      const file = firmware.source()?.path;
      if (!workspace && (!file || !firmware.emulatorLoaded())) {
        setDraft(true);
        setNote('Boot firmware with its default card, or choose a card for a new workspace.');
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
        firmware.updateWorkspaceBuild(created.document.firmware.imageSha256);
      }
      setNote(
        card()
          ? 'Working card now saves to this copy. Previous captures stayed in the original.'
          : 'Saved. Start the workspace to switch from the default card to the saved copy.',
      );
    });
  }

  /** A firmware (the command line, Choose file) makes a new unsaved workspace that replaces the slot. */
  async function newFromFirmware(input: { path: string; card?: string; runtime?: boolean }) {
    await workspaces.ready;
    const file = input.path.split(/[\\/]/).pop() || input.path;
    let started = false;
    try {
      // one job from the first moment: the steps below can take seconds each, and the window shows which one it is on
      await options.jobs.runJob(`Opening ${file}`, { group: 'library' }, async (job) => {
        if (!(await step(job, 'Checking the current workspace…', mayReplace))) return;
        await run(async () => {
          // the new slot is built first: when that fails the old one stays, and so does the app's attachment to it
          const workspace = await step(job, 'Creating workspace and building its card…', () =>
            host.createUnsaved({
              firmware: input.path,
              card: input.card,
              runtime: input.runtime ?? firmware.defaultRuntime(),
              dsp: firmware.defaultDsp(),
            }),
          );
          await step(job, 'Closing the previous workspace…', detach);
          accept(workspace, true);
          await start(workspace, undefined, job);
          started = true;
        });
      });
    } catch (e) {
      if (!(e instanceof JobBusyError)) throw e;
    }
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
        const known = workspace.document.target;
        // A device target is written once its id is known; until then the previous one stays (this runs again when the id arrives).
        if (target.kind === 'midi' && !deviceId) return;
        const next: WorkspaceTarget =
          target.kind === 'midi' ? { kind: 'device', port: target.port, device: deviceId! } : { kind: 'emulator' };
        if (JSON.stringify(next) === JSON.stringify(known)) return;
        void host
          .setTarget(workspace.root, next)
          .then((updated) => {
            if (untrack(saved)?.root === updated.root) setSaved(updated);
          })
          .catch((e) => setError(e instanceof Error ? e.message : String(e)));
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
    error,
    note,
    draft,
    dirty,
    disabled,
    open,
    saveAs,
    captureContext: () => {
      const workspace = saved()?.document;
      return card() && workspace
        ? { id: workspace.id, saved_checkpoint: workspace.checkpoint, working_card: true }
        : undefined;
    },
    newWorkspace: async () => {
      if (!(await mayDiscard())) return;
      return run(async () => {
        await checkpointSlot(true);
        await detach();
        setSaved(undefined);
        setDspWorkspace(undefined);
        setName(UNTITLED);
        setDraft(true);
      });
    },
    create: (source: 'image' | 'folder') =>
      run(async () => {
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
        setNote('Saved. Start the workspace when you are ready.');
      }),
    save: () => {
      const workspace = saved();
      if (!workspace) return saveAs();
      return run(async () => {
        // Save also saves the running state of the pair, when the runtime is one the emulator can save
        const mount = card();
        const next = await (mount
          ? host.save(workspace.root, mount, name(), { resume: true })
          : host.save(workspace.root, mount, name()));
        accept(next);
        if (mount) firmware.updateWorkspaceBuild(next.document.firmware.imageSha256);
        setNote(
          !mount
            ? 'Workspace saved.'
            : resumable(next.document)
              ? 'Working card checkpoint saved. The next open resumes the running state.'
              : 'Working card checkpoint saved.',
        );
      });
    },
    saveDsp: async (module: string, source?: DspReportSource) => {
      const root = saved()?.root;
      if (!root || disabled()) return;
      await run(async () => {
        const next = await host.saveDsp(root, module, source);
        setSaved(next);
        setNote(source ? 'DSP report saved.' : 'DSP selection saved.');
      });
      const failure = error();
      if (failure) throw new Error(failure);
    },
    start: () =>
      run(async () => {
        const workspace = saved();
        if (workspace && !card()) await start(workspace);
      }),
    locate: () =>
      run(async () => {
        const workspace = saved();
        if (!workspace || card()) return;
        const path = await options.pickFirmware(workspace.document.firmware.path);
        if (path) await start(workspace, path);
      }),
    revert: async () => {
      const workspace = saved();
      if (
        !workspace ||
        !card() ||
        !(await options.confirm('Discard the working card changes and reload the last saved checkpoint?'))
      )
        return;
      return run(async () => {
        await detach();
        await start(workspace);
      });
    },
    close: async () => {
      if (!(await mayDiscard())) return;
      return run(async () => {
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
      await run(async () => {
        setSaved(await host.setRuntime(workspace.root, on));
        await firmware.setWorkspaceRuntime(on);
      });
    },
    /** The DSP tick with a workspace open: the document keeps the choice and the workspace restarts on it. */
    setDsp: async (on: boolean) => {
      const workspace = saved();
      if (!workspace || !card()) return;
      await run(async () => {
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
        await run(async () => {
          accept(plan.workspace, true);
          await start(plan.workspace);
        });
      } else if (plan.kind === 'select-device') {
        await run(async () => {
          accept(plan.workspace, true);
          await moveTarget(() => options.selectTarget(plan.target));
        });
      }
    },
    attach: () =>
      run(async () => {
        const workspace = saved();
        if (!workspace) return;
        const path = await host.pick('attachment');
        if (path) {
          const next = await host.attach(workspace.root, path);
          setSaved(next);
          setNote('Attachment copied into the workspace folder.');
        }
      }),
    openAttachment: (item: WorkspaceDocument['attachments'][number]) =>
      run(async () => {
        const workspace = saved();
        if (!workspace) return;
        if (item.kind === 'capture') {
          await options.openCapture({ name: item.name, text: () => host.readCapture(workspace.root, item.path) });
        } else await host.openAttachment(workspace.root, item.path);
      }),
  };
  return api;
}
