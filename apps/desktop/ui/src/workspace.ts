import { batch, createSignal } from 'solid-js';
import type {
  DspReportSource,
  SavedWorkspace,
  WorkspaceDocument,
  WorkspaceHost,
} from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { WorkspaceBoot } from './emulator/firmware';
import { startupPlan } from './startup-plan';
import type { Workspaces } from './workspaces';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';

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
    updateWorkspaceBuild(imageSha256: string | null): void;
    closeWorkspace(): Promise<void>;
  };
  workspaces: Workspaces;
  selectEmulator(): Promise<void>;
  selectTarget(target: Target): Promise<void>;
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
  const dirty = () => !!card() || name() !== (saved()?.document.name ?? UNTITLED);
  const isSlot = () => {
    const root = saved()?.root;
    return root !== undefined && workspaces.isSlot(root);
  };
  /** The unsaved slot keeps its card: it is checkpointed when the workspace is left, so leaving it needs no question. */
  async function checkpointSlot() {
    const workspace = saved();
    const mount = card();
    if (workspace && mount && isSlot()) {
      const next = await host.save(workspace.root, mount, name());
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
        !(await host.changed(workspace.root, mount)) ||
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
      await checkpointSlot();
      await detach();
      accept(workspace, true);
    });
  }

  async function start(workspace: SavedWorkspace, replacement?: string) {
    const [next, mount] = await host.mount(workspace.root, replacement);
    const pin = next.document.firmware;
    // a card without a checkpoint is fresh: the defaults go on it once, then it is checkpointed (the next open has a used card)
    let latest = next;
    try {
      await options.selectEmulator();
      if (
        !(await firmware.bootWorkspace({
          path: pin.path,
          card: mount,
          runtime: pin.runtime,
          dsp: pin.dsp,
          sourceSha256: pin.sha256,
          imageSha256: pin.imageSha256 ?? undefined,
          fresh: next.document.checkpoint === null,
          preserve: () => host.preserve(mount),
          checkpoint: async () => {
            latest = await host.save(next.root, mount, name());
            accept(latest);
            firmware.updateWorkspaceBuild(latest.document.firmware.imageSha256);
          },
        }))
      )
        throw new Error('Could not start the workspace. See the emulator or Log for details.');
    } catch (error) {
      await host.release(mount).catch(() => {});
      throw error;
    }
    accept(latest);
    setCard(mount);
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
      if (card()) firmware.updateWorkspaceBuild(created.document.firmware.imageSha256);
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
    if (!(await mayReplace())) return false;
    let started = false;
    await run(async () => {
      await detach();
      const workspace = await host.createUnsaved({
        firmware: input.path,
        card: input.card,
        runtime: input.runtime ?? firmware.defaultRuntime(),
        dsp: firmware.defaultDsp(),
      });
      accept(workspace, true);
      await start(workspace);
      started = true;
    });
    return started;
  }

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
        await checkpointSlot();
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
        const next = await host.save(workspace.root, card(), name());
        accept(next);
        if (card()) firmware.updateWorkspaceBuild(next.document.firmware.imageSha256);
        setNote(card() ? 'Working card checkpoint saved.' : 'Workspace saved.');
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
        await checkpointSlot();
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
          await options.selectTarget(plan.target);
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
