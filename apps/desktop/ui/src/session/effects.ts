// The steps and the inquiries of the session, each bound to a verb of its owner: the host, the document, the emulator and device targets, the writer,
// the layout, the workspaces list, the app's target and the question UI. No rule lives here: the planner decided what to do and in which
// order, and every `switch` below only names the owner's verb for a step. (Which workspace state a verb applies to is the owner's.)
import { batch } from 'solid-js';
import {
  forkedDocument,
  type SavedWorkspace,
  type WorkspaceDocument,
  type WorkspaceHost,
} from '@digi/workbench-core/host/workspace.ts';
import { markReported, type JobHandle, type JobLogger } from '@digi/workbench-core/jobs/jobs.ts';
import type { LeaveChoice } from '../workspace/workspace-decisions';
import type { WorkspaceDocumentOwner } from '../workspace/workspace-document';
import {
  withDsp,
  withDspModule,
  withEmulator,
  withFirstTarget,
  withLastSeen,
  withName,
  withNewCard,
  withRestoreCheckpoint,
  withRuntime,
  withTarget,
  withoutImagePin,
} from '../workspace/workspace-edits';
import { startFailure } from '../workspace/workspace-failure';
import { withMachineFields } from '../workspace/workspace-machine';
import type { Workspaces } from '../workspace/workspaces';
import type { DeviceTarget } from './target/device';
import type { EmulatorTarget } from './target/emulator';
import type { Draft } from './command';
import { Reported, type StepContext, type StepResult } from './executor';
import type { Answers, Edit, Inquiry, Step } from './plan';
import { fileName } from './planner/boot';
import type { PrepareCard } from '../firmware/card-prepare';
import type { Staged } from './staged';
import type { SessionView } from './view';
import type { WorkingCopy } from './working-copy';
import type { Writer } from './writer';
import { errorText } from '@digi/error-text';

/** The id of a new workspace: one plain folder name (the host names the working folder by it). */
const newWorkspaceId = () => `ws-${crypto.randomUUID()}`;

export interface EffectsDeps {
  host: Pick<
    WorkspaceHost,
    | 'pick'
    | 'open'
    | 'create'
    | 'createUnsaved'
    | 'createHardware'
    | 'createUnsavedHardware'
    | 'openSlot'
    | 'resetSlot'
    | 'saveAs'
    | 'addEmulator'
    | 'replaceCard'
    | 'copyDspReport'
    | 'exportCard'
    | 'restoreRecovery'
    | 'revealFirmware'
    | 'revealCard'
  >;
  document: WorkspaceDocumentOwner;
  workspaces: Pick<Workspaces, 'ready' | 'loadLast' | 'note'>;
  layout: { adopt(from: string, to: string): void };
  /** The targets of a workspace: the steps call their verbs. */
  emulator: EmulatorTarget;
  device: DeviceTarget;
  writer: Writer;
  workingCopy: WorkingCopy;
  view: SessionView;
  logJob: JobLogger;
  /** The files a new emulator workspace's card holds before its first boot. */
  prepareCard: PrepareCard;
  announce(text: string): void;
  /** Cancel the jobs that are to end before the app goes, and wait for them; false: they moved on since `asked` (close-guard.ts). */
  stopWork(asked: string): Promise<boolean>;
  /** The question UI. */
  ask: {
    confirm(message: string, action: string, signal: AbortSignal, stay?: string): Promise<boolean>;
    decide(
      prompt: { message: string; save: string; discard: string; stay?: string },
      signal: AbortSignal,
    ): Promise<LeaveChoice>;
    pickFirmware(start: string | null): Promise<string | null>;
    /** The New Workspace dialog: open while the question is pending; its answer is the dialog's result, an abort is a Cancel. */
    draft(signal: AbortSignal): Promise<Draft | null>;
  };
  /** The session's `quitting` state is entered: nothing writes the workspace from here. `hostKeeps`: the host keeps the workspace. */
  enterQuitting(hostKeeps: boolean): void;
}

export function createEffects(deps: EffectsDeps) {
  const { host, document, workspaces, emulator, device, writer, view, workingCopy } = deps;

  const logFailure = (text: string, e: unknown) => {
    deps.logJob({ group: 'library', level: 'error', text, detail: errorText(e) });
    markReported(e);
  };

  /** A line in the Log (through the job, when there is one) and the status bar's last-event text. */
  function note(job: JobHandle | undefined, text: string) {
    if (job) job.note(text);
    else deps.logJob({ group: 'library', level: 'info', text });
    deps.announce(text);
  }

  /** The workspace is the open one. */
  function accept(workspace: SavedWorkspace) {
    batch(() => {
      document.open(workspace);
      view.opened(workspace);
    });
    workspaces.note(workspace);
  }

  /** The document edit of an `Edit`, from what the plan staged. */
  function editOf(edit: Edit, staged: Staged): (doc: WorkspaceDocument) => WorkspaceDocument {
    switch (edit.edit) {
      case 'name':
        return (doc) => withName(doc, edit.name);
      case 'restoreCheckpoint':
        return (doc) => withRestoreCheckpoint(doc, edit.restore);
      case 'runtime':
        return (doc) => withRuntime(doc, edit.on);
      case 'dsp':
        return (doc) => withDsp(doc, edit.on);
      case 'dspModule': {
        const folder = edit.report ? staged.take('dspReport') : undefined;
        return (doc) => withDspModule(doc, edit.module, folder);
      }
      case 'target':
        return (doc) => withTarget(doc, edit.target, edit.port);
      case 'firstTarget':
        return (doc) => withFirstTarget(doc, edit.device, { port: edit.port });
      case 'firstEmulator': {
        const added = staged.take('addedEmulator');
        return (doc) => withFirstTarget(doc, added.device, { emulator: added.emulator });
      }
      case 'addedEmulator': {
        const added = staged.take('addedEmulator');
        return (doc) => withEmulator(doc, added.emulator);
      }
      case 'newCard': {
        const base = staged.take('replacedBase');
        return (doc) => withNewCard(doc, base);
      }
      case 'lastSeen':
        return (doc) => withLastSeen(doc, edit.seen);
      case 'document':
        return () => edit.document;
      case 'withoutImagePin':
        return withoutImagePin;
    }
  }

  /** What a plan's `create` builds. */
  async function create(
    spec: Extract<Step, { kind: 'create' }>['spec'],
    job: JobHandle | undefined,
  ): Promise<SavedWorkspace> {
    const waiting = (text: string) => note(job, text);
    switch (spec.kind) {
      case 'unsaved': {
        const { kind: _kind, ...input } = spec;
        // a card the user gave is their own: nothing is prepared on it
        const prepared =
          input.card === undefined ? await deps.prepareCard(input.firmware, input.runtime, waiting) : undefined;
        return host.createUnsaved({ ...input, ...(prepared && { prepared }) });
      }
      case 'folder': {
        const { kind: _kind, ...input } = spec;
        const prepared = await deps.prepareCard(input.firmware, input.runtime, waiting);
        return host.create({ ...input, ...(prepared && { prepared }) });
      }
      case 'hardware':
        return host.createHardware(spec.destination, spec.name, spec.model, spec.port);
      case 'unsavedHardware':
        return host.createUnsavedHardware(spec.model, spec.port);
    }
  }

  /** Save As: the copy is a new workspace (its id is new, and the working folder is named by it), made from the latest document, named by the folder the user chose. */
  async function saveAs(step: Extract<Step, { kind: 'saveAs' }>): Promise<SavedWorkspace> {
    const doc = document.current();
    const root = document.root();
    if (!doc) throw new Error('No workspace is open.');
    const fork = forkedDocument(doc, newWorkspaceId(), fileName(step.destination));
    const written = await host.saveAs({
      destination: step.destination,
      document: fork,
      capture: step.capture,
      card: emulator.mount(),
      from: root,
    });
    return { root: written.root, document: withMachineFields(fork, written.machine) };
  }

  async function buildCard(step: Extract<Step, { kind: 'buildCard' }>, staged: Staged) {
    const root = document.root();
    if (!root) throw new Error('No workspace is open.');
    const { build } = step;
    if (build.mode === 'addEmulator') {
      staged.put('addedEmulator', await host.addEmulator(root, build.path, build.runtime, build.dsp));
      return;
    }
    const { pin } = build;
    const built = await host.replaceCard(root, pin.path, pin.runtime, pin.dsp, build.source, build.input);
    const base = built.card.baseSha256;
    if (!base) throw new Error('the new card has no base hash');
    staged.put('replacedBase', base);
  }

  async function exportCard(step: Extract<Step, { kind: 'exportCard' }>, staged: Staged) {
    const root = document.root();
    const doc = document.current();
    if (!root || !doc) throw new Error('No workspace is open.');
    // a running card's overlay was written to the recovery copy by the step before: the export reads it with the fields that write made
    const written = step.persisted ? staged.take('persisted') : undefined;
    await host.exportCard(root, written ? withMachineFields(doc, written.machine) : doc, step.destination);
  }

  async function persist(step: Extract<Step, { kind: 'persist' }>, context: StepContext) {
    const { kind: _kind, text: _text, copy, ...request } = step;
    const doc = document.current();
    if (copy) workingCopy.stale();
    const done = await writer.persister.persist(request, context.job);
    // the writer has shown its notice; the job around the write logs why it failed
    if (!done) throw new Reported(writer.failure());
    if (copy) workingCopy.made(doc, copy.digest);
    const written = writer.last();
    if (written) context.staged.put('persisted', written);
  }

  /** A failed start shows its notice, and the run fails (the Log has the error). */
  const startFails = <T>(work: Promise<T>): Promise<T> =>
    work.catch((error: unknown) => {
      view.fail(startFailure(error), error);
      throw error;
    });

  async function perform(step: Step, context: StepContext): Promise<StepResult> {
    const { job, signal, staged } = context;
    switch (step.kind) {
      case 'persist':
        return persist(step, context);
      case 'saveAs':
        return void staged.put('saveAs', await saveAs(step));
      case 'create':
        return void staged.put('create', await create(step.spec, job));
      case 'openSlot':
        return void staged.put('openSlot', await host.openSlot());
      case 'resetSlot':
        return void staged.put('resetSlot', await host.resetSlot());
      case 'setDocument':
        return accept('take' in step ? staged.take(step.take) : step.workspace);
      case 'adoptLayout':
        // the copy has a new id: it starts with the layout of the original
        return void deps.layout.adopt(step.from, staged.take('saveAs').document.id);
      case 'edit':
        return document.edit(editOf(step.edit, staged));
      case 'mount':
        return startFails(emulator.mountCard(step.replacement));
      case 'boot':
        return startFails(
          emulator.boot(step.why, signal, { job, notice: (text) => note(job, text) }, { cold: !!step.cold }),
        );
      case 'reboot':
        // the controller refused it: the emulator keeps what it ran, and the failure is the run's (logged once)
        return emulator.reboot(step.how, step.why, signal, { job, notice: (text) => note(job, text) });
      case 'rebuild':
        return emulator.rebuild();
      case 'installModules':
        return emulator.updateCardModules(step.ids, { job, notice: (text) => note(job, text) });
      case 'refollow':
        return emulator.refollow();
      case 'preserve':
        return emulator.preserve();
      case 'stop':
        return emulator.detach();
      case 'stopWork':
        if (await deps.stopWork(step.warned)) return;
        throw new Error(
          'The running job moved on while the workspace was saved. Quit again to see what quitting does now.',
        );
      case 'selectTarget': {
        // the target that owns it opens it; a failure is the step's, so nothing after it (the document's target) is written
        const owner = [emulator, device].find((candidate) => candidate.owns(step.target));
        if (!owner) throw new Error('There is no such target.');
        return owner.attach(step.target);
      }
      case 'adopt':
        return emulator.adopt(signal, { job, notice: (text) => note(job, text) });
      case 'buildCard':
        return buildCard(step, staged);
      case 'copyDspReport': {
        const root = document.root();
        if (!root) throw new Error('No workspace is open.');
        return void staged.put('dspReport', await host.copyDspReport(root, step.module, step.source));
      }
      case 'exportCard':
        return exportCard(step, staged);
      case 'reveal': {
        const workspace = document.workspace();
        if (!workspace) throw new Error('No workspace is open.');
        return step.what === 'firmware'
          ? host.revealFirmware(workspace.root)
          : host.revealCard(workspace.root, workspace.document);
      }
      case 'discardWorking':
        // the offer of the copy goes with it
        view.offerRecovery(undefined);
        return workingCopy.discard(step.id, !!step.whenClean);
      case 'note':
        return note(job, step.text);
      case 'warn':
        return view.warn(step.text);
      case 'offerRecovery':
        return view.offerRecovery(step.offer);
      case 'hostQuit':
        // the state is `quitting` from here; the answer goes back to the host through `submit`'s result (bindQuit)
        return deps.enterQuitting(!!step.hostKeeps);
      case 'clearNotice':
        return view.fail(undefined);
    }
  }

  /** A question to ask or a read to make: it changes nothing. */
  async function ask(inquiry: Inquiry, signal: AbortSignal): Promise<Partial<Answers>> {
    switch (inquiry.ask) {
      case 'last':
        await workspaces.ready;
        return { last: (await workspaces.loadLast()) ?? null };
      case 'native':
        await emulator.settle(signal);
        return { native: true };
      case 'path':
        return { path: await host.pick('open') };
      case 'folder':
        return { opened: await host.open(inquiry.path) };
      case 'draft':
        return { draft: await deps.ask.draft(signal) };
      case 'destination':
        return { destination: await host.pick(inquiry.purpose, inquiry.name), destinationFor: inquiry.for };
      case 'device':
        // a device that does not answer is an answer: the plan says so; a stop of the run is no failure to report
        return {
          device: await device.identify(inquiry.port, signal).catch((e: unknown) => {
            if (!signal.aborted) logFailure('Identifying the device failed', e);
            return null;
          }),
        };
      case 'cardChange':
        return { cardChange: (await emulator.change()) ?? null };
      case 'leave':
        return {
          warned: inquiry.warned,
          leave: await deps.ask.decide(
            { message: inquiry.message, save: inquiry.save, discard: inquiry.discard, stay: inquiry.stay },
            signal,
          ),
        };
      case 'confirm':
        return {
          ...(inquiry.warned && { warned: inquiry.warned }),
          confirm: await deps.ask.confirm(inquiry.message, inquiry.action, signal, inquiry.stay),
        };
      case 'firmware':
        return { firmware: await deps.ask.pickFirmware(inquiry.start) };
      case 'input':
        return { input: await host.pick(inquiry.source) };
      case 'recovery': {
        const workspace = document.workspace();
        if (!workspace) throw new Error('No workspace is open.');
        return { recovery: await host.restoreRecovery(workspace.root, workspace.document.id) };
      }
    }
  }

  return {
    ask,
    perform,
    logFailure,
  };
}

export type Effects = ReturnType<typeof createEffects>;
