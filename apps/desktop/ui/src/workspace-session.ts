import { batch, createSignal } from 'solid-js';
import type { DspReportSource, SavedSession, SessionDocument, SessionHost } from '@digi/workbench-core/host/session.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { SessionBoot } from './emulator/firmware';
import { startupPlan } from './startup-plan';
import type { WorkspaceSessions } from './workspace-sessions';
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';

const UNTITLED = 'Untitled Session';

export function createWorkspaceSession(options: {
  host: SessionHost;
  pickFirmware(start: string | null): Promise<string | null>;
  firmware: {
    source(): { path: string } | undefined;
    emulatorLoaded(): boolean;
    defaultRuntime(): boolean;
    defaultDsp(): boolean;
    bootSession(pin: SessionBoot): Promise<boolean>;
    setSessionRuntime(runtime: boolean): Promise<void>;
    updateSessionBuild(imageSha256: string | null): void;
    closeSession(): Promise<void>;
  };
  sessions: WorkspaceSessions;
  selectEmulator(): Promise<void>;
  selectTarget(target: Target): Promise<void>;
  /** Asks in the app's own UI (no browser dialog). */
  confirm(message: string): Promise<boolean>;
  blocked(): boolean;
  openCapture(file: Pick<File, 'name' | 'text'>): Promise<void>;
  clearCapture(): void;
}) {
  const { host, firmware, sessions } = options;
  const [saved, setSaved] = createSignal<SavedSession>();
  const [dspSession, setDspSession] = createSignal<SavedSession>();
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
    return root !== undefined && sessions.isSlot(root);
  };
  /** The unsaved slot keeps its card: it is checkpointed when the session is left, so leaving it needs no question. */
  async function checkpointSlot() {
    const session = saved();
    const mount = card();
    if (session && mount && isSlot()) {
      const next = await host.save(session.root, mount, name());
      accept(next);
      firmware.updateSessionBuild(next.document.firmware.imageSha256);
    }
  }
  async function mayDiscard() {
    if (!card() && !dirty()) return true;
    if (isSlot() && card()) return true;
    return options.confirm('Close this session and discard any changes since the last checkpoint?');
  }
  /** A new firmware replaces the unsaved slot: ask first when its card changed since its last checkpoint. */
  async function mayReplace() {
    const session = saved();
    const mount = card();
    if (session && mount && isSlot()) {
      return (
        !(await host.changed(session.root, mount)) ||
        options.confirm('Replace the unsaved session? Its card changed since the last checkpoint.')
      );
    }
    return mayDiscard();
  }

  function accept(session: SavedSession, switched = false) {
    const { document } = session;
    batch(() => {
      setSaved(session);
      if (switched) setDspSession(session);
      setName(document.name);
      setDraft(false);
    });
    sessions.note(session);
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
    if (mount) await firmware.closeSession();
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
      const session = await host.open(path);
      await checkpointSlot();
      await detach();
      accept(session, true);
    });
  }

  async function start(session: SavedSession, replacement?: string) {
    const [next, mount] = await host.mount(session.root, replacement);
    const pin = next.document.firmware;
    // a card without a checkpoint is fresh: the defaults go on it once, then it is checkpointed (the next open has a used card)
    let latest = next;
    try {
      await options.selectEmulator();
      if (
        !(await firmware.bootSession({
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
            firmware.updateSessionBuild(latest.document.firmware.imageSha256);
          },
        }))
      )
        throw new Error('Could not start the session. See the emulator or Log for details.');
    } catch (error) {
      await host.release(mount).catch(() => {});
      throw error;
    }
    accept(latest);
    setCard(mount);
    void host
      .track(sessions.isSlot(latest.root) ? latest.root : null, sessions.isSlot(latest.root) ? mount : null)
      .catch(() => {});
    setNote('Working card mounted. Save to write a checkpoint.');
  }

  async function saveAs() {
    await run(async () => {
      const session = saved();
      const file = firmware.source()?.path;
      if (!session && (!file || !firmware.emulatorLoaded())) {
        setDraft(true);
        setNote('Boot firmware with its default card, or choose a card for a new session.');
        return;
      }
      const copyName = session ? `${name()} Copy` : name();
      const destination = await host.pick('save', copyName);
      if (!destination) return;
      const created = await host.create({
        destination,
        name: copyName,
        firmware: file ?? '',
        source: 'live',
        card: card(),
        fork: session?.root,
        runtime: firmware.defaultRuntime(),
        dsp: firmware.defaultDsp(),
      });
      // A live fork has the same immutable base and the same working writes.
      // Keep playing. All subsequent saves go to the copy, not the original.
      accept(created, true);
      if (card()) firmware.updateSessionBuild(created.document.firmware.imageSha256);
      setNote(
        card()
          ? 'Working card now saves to this copy. Previous captures stayed in the original.'
          : 'Saved. Start the session to switch from the default card to the saved copy.',
      );
    });
  }

  /** A firmware (the command line, Choose file) makes a new unsaved session that replaces the slot. */
  async function newFromFirmware(input: { path: string; card?: string; runtime?: boolean }) {
    await sessions.ready;
    if (!(await mayReplace())) return false;
    let started = false;
    await run(async () => {
      await detach();
      const session = await host.createUnsaved({
        firmware: input.path,
        card: input.card,
        runtime: input.runtime ?? firmware.defaultRuntime(),
        dsp: firmware.defaultDsp(),
      });
      accept(session, true);
      await start(session);
      started = true;
    });
    return started;
  }

  const api = {
    saved,
    dspSession,
    card,
    name,
    setName,
    recent: sessions.recent,
    busy,
    error,
    note,
    draft,
    dirty,
    disabled,
    open,
    saveAs,
    captureContext: () => {
      const session = saved()?.document;
      return card() && session
        ? { id: session.id, saved_checkpoint: session.checkpoint, working_card: true }
        : undefined;
    },
    newSession: async () => {
      if (!(await mayDiscard())) return;
      return run(async () => {
        await checkpointSlot();
        await detach();
        setSaved(undefined);
        setDspSession(undefined);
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
        setNote('Saved. Start the session when you are ready.');
      }),
    save: () => {
      const session = saved();
      if (!session) return saveAs();
      return run(async () => {
        const next = await host.save(session.root, card(), name());
        accept(next);
        if (card()) firmware.updateSessionBuild(next.document.firmware.imageSha256);
        setNote(card() ? 'Working card checkpoint saved.' : 'Session saved.');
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
        const session = saved();
        if (session && !card()) await start(session);
      }),
    locate: () =>
      run(async () => {
        const session = saved();
        if (!session || card()) return;
        const path = await options.pickFirmware(session.document.firmware.path);
        if (path) await start(session, path);
      }),
    revert: async () => {
      const session = saved();
      if (
        !session ||
        !card() ||
        !(await options.confirm('Discard the working card changes and reload the last saved checkpoint?'))
      )
        return;
      return run(async () => {
        await detach();
        await start(session);
      });
    },
    close: async () => {
      if (!(await mayDiscard())) return;
      return run(async () => {
        await checkpointSlot();
        await detach();
        sessions.clearLast();
        setSaved(undefined);
        setDspSession(undefined);
        setName(UNTITLED);
        setDraft(false);
      });
    },
    newFromFirmware,
    /** The runtime tick with a session open: the document keeps the choice and the session restarts on it. */
    setRuntime: async (on: boolean) => {
      const session = saved();
      if (!session || !card()) return;
      await run(async () => {
        setSaved(await host.setRuntime(session.root, on));
        await firmware.setSessionRuntime(on);
      });
    },
    /** What the app does at its start (`startupPlan`). */
    startup: async (launch: Pick<EmuLaunch, 'syx' | 'card' | 'runtime'>, loadOnStart: boolean) => {
      await sessions.ready;
      const plan = startupPlan(
        launch,
        { loadOnStart },
        launch.syx || !loadOnStart ? undefined : await sessions.loadLast(),
      );
      if (plan.kind === 'new-unsaved') {
        await newFromFirmware({ path: plan.firmware, card: plan.card, runtime: plan.runtime });
      } else if (plan.kind === 'open') {
        await run(async () => {
          accept(plan.session, true);
          await start(plan.session);
        });
      } else if (plan.kind === 'select-device') {
        await run(async () => {
          accept(plan.session, true);
          await options.selectTarget(plan.target);
        });
      }
    },
    attach: () =>
      run(async () => {
        const session = saved();
        if (!session) return;
        const path = await host.pick('attachment');
        if (path) {
          const next = await host.attach(session.root, path);
          setSaved(next);
          setNote('Attachment copied into the session folder.');
        }
      }),
    openAttachment: (item: SessionDocument['attachments'][number]) =>
      run(async () => {
        const session = saved();
        if (!session) return;
        if (item.kind === 'capture') {
          await options.openCapture({ name: item.name, text: () => host.readCapture(session.root, item.path) });
        } else await host.openAttachment(session.root, item.path);
      }),
  };
  return api;
}
