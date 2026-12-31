// The owner of the target test of a recording: the script, what the device needs first, the projects, the steps that
// ran and the report. Its work goes through the recording's activity; the views only show it.
import { batch, createMemo, createResource, createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { EffectTake } from '@digi/workbench-core/audition/capture.ts';
import { runEffectTargetTest, type TargetArtifacts } from '@digi/workbench-core/audition/effect-target-test.ts';
import { flowModules, planProvision, provision } from '@digi/workbench-core/audition/provision.ts';
import {
  defaultSendScenario,
  parseTargetScenario,
  TARGET_SCRIPT_LIMIT,
} from '@digi/workbench-core/audition/target-scenario.ts';
import { currentProject, restorePendingProject } from '@digi/workbench-core/audition/test-project.ts';
import { projectLabel } from '@digi/workbench-core/audition/project-panel.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { panels } from '@digi/workbench-core/data/faceplates.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { Activity, Work, WorkOptions } from '../activity';
import { captureSource, type RecordingTarget } from '../recording-target';

export type TargetReport = Awaited<ReturnType<typeof runEffectTargetTest>>;
export type StepResult = TargetReport['steps'][number];
type Script = { name: string; text: string };

const CLOSE_WARNING = 'A target test runs. Your project is not loaded again yet.';

/** The keys a test plays on a device. */
const controls = (device: string) => {
  const panel = panels[device];
  const trigger = panel?.keys.find((key) => key.style === 'trig' && key.legend === '1')?.code;
  const sendEncoder = panel?.knobs.find((knob) => knob.label === 'A')?.encoder;
  return trigger !== undefined && sendEncoder !== undefined ? { trigger, sendEncoder } : undefined;
};

/** Slots are 1 to 128 on the device's own screens; the flow takes them 0-based. */
const slot = (text: string) => (/^\d+$/.test(text) && +text >= 1 && +text <= 128 ? +text - 1 : undefined);

const withoutPcm = (take: EffectTake | undefined) => {
  if (!take) return;
  const { pcm, ...metadata } = take;
  return { ...metadata, frames: pcm.byteLength / 8 };
};

export function createTargetTest(activity: Activity, target: () => RecordingTarget, module: string) {
  const [reading, setReading] = createSignal(false);
  const [error, setError] = createSignal('');
  const [selected, setSelected] = createSignal('0');
  const [opened, setOpened] = createSignal<Script>();
  const [saved, setSaved] = createSignal(false);
  const [keep, setKeep] = createSignal(false);
  const [testSlot, setTestSlot] = createSignal('');
  const [results, setResults] = createSignal<StepResult[]>([]);
  const [report, setReport] = createSignal<TargetReport>();
  const [artifacts, setArtifacts] = createSignal<TargetArtifacts>();

  const [catalog] = createResource(async () => {
    try {
      return { scripts: (await target().listScenarios?.(module)) ?? [] };
    } catch (cause) {
      return { scripts: [], error: `Scripts did not list. ${errorText(cause)}` };
    }
  });
  const [pending, { refetch: recheckPending }] = createResource(() => target().journal.read());
  // The original project is the one the device has loaded: shown with its name, never typed.
  const [original, { refetch: recheckOriginal }] = createResource(async () => {
    try {
      return await currentProject(await target().binding.session(), registry);
    } catch {
      return undefined;
    }
  });
  const provisions = createMemo(() => !!target().provision);
  // The flow's modules and the module under test: current and loaded, or the user is asked before they are installed.
  const [setup, { refetch: recheckSetup }] = createResource(provisions, async () => {
    const port = target().provision;
    if (!port) return undefined;
    try {
      const rows = await port.rows();
      const flow = flowModules(rows);
      if (!flow.ok) return flow;
      const plan = planProvision(rows, [...flow.ids, module]);
      return plan.ok ? { ...plan, ids: flow.ids, carrier: flow.carrier } : plan;
    } catch (cause) {
      return { ok: false as const, error: `Modules did not read. ${errorText(cause)}` };
    }
  });

  /** Reads again what the test read of the target. */
  function recheck() {
    void recheckSetup();
    void recheckPending();
    void recheckOriginal();
  }

  const scripts = () => settled(catalog)?.scripts ?? [];
  const scenario = createMemo(() => {
    const script = selected() === 'file' ? opened() : scripts()[Number(selected())];
    if (!script) {
      const listed = settled(catalog);
      if (selected() !== 'file' && listed && !listed.error) return { parsed: defaultSendScenario(module) };
      return;
    }
    try {
      const parsed = parseTargetScenario(script.text);
      if (parsed.module !== module)
        throw new Error(`Select ${parsed.module} to run this script. The selected module is ${module}.`);
      return { parsed };
    } catch (cause) {
      return { error: `${script.name} · ${errorText(cause)}` };
    }
  });
  const setupReady = () => {
    if (!provisions()) return true;
    const plan = settled(setup);
    return !!plan?.ok && plan.needed.length === 0;
  };
  // Empty: the flow picks the highest empty slot; a typed slot must be valid (the flow refuses an occupied one).
  const slotValid = () => !keep() || testSlot().trim() === '' || slot(testSlot().trim()) !== undefined;
  // The current project has a slot of its own that the flow can save to.
  const saveable = () => (settled(original)?.slot ?? -1) >= 0;
  const locked = () => activity.busy() || reading();
  const canRun = () =>
    setupReady() &&
    !setup.loading &&
    !original.loading &&
    pending.state === 'ready' &&
    !locked() &&
    !!scenario()?.parsed &&
    slotValid() &&
    saveable() &&
    saved() &&
    !settled(pending);

  function select(script: string) {
    batch(() => {
      setSelected(script);
      setResults([]);
      setReport(undefined);
      setError('');
    });
  }

  async function open(file: File) {
    if (locked()) return;
    select('file');
    setOpened(undefined);
    setReading(true);
    try {
      if (!/\.toml$/i.test(file.name)) throw new Error('Choose a .toml target script.');
      if (file.size > TARGET_SCRIPT_LIMIT) throw new Error('Target scenario exceeds 64 KiB.');
      setOpened({ name: file.name, text: await file.text() });
    } catch (cause) {
      setError(`Did not open the script. ${errorText(cause)}`);
    } finally {
      setReading(false);
    }
  }

  /** What to do about the project that the journal still holds; undefined: the user's project is loaded. */
  async function projectLeft(held: RecordingTarget) {
    const left = await held.journal.read();
    if (!left) return;
    const name = left.slots.find((entry) => entry.slot === left.originalSlot)?.name;
    return `Did not load your project (${projectLabel(left.originalSlot, name)}). Load it on the device.`;
  }

  /** One piece of work on the target; `what` starts the message of a failure. */
  async function working(
    options: Pick<WorkOptions, 'label' | 'phase' | 'closeWarning'>,
    what: string,
    work: (work: Work) => Promise<void>,
  ) {
    const held = target();
    setError('');
    try {
      await activity.run({ ...options, module, quiet: () => held.quiet() }, work);
    } catch (cause) {
      setError(what ? `${what} ${errorText(cause)}` : errorText(cause));
    } finally {
      recheck();
    }
  }

  async function run() {
    const parsed = scenario()?.parsed;
    const held = target();
    const source = captureSource(held);
    if (!parsed || !source || !canRun()) return;
    const { checkTakes, publishRun } = held;
    if (!checkTakes) return void setError('This host cannot run target test checks.');
    const flow = settled(setup);
    const projectCarrier = flow?.ok ? flow.carrier : undefined;
    if (!projectCarrier) return void setError('No module in the library brings in the project service.');
    const keeping = keep();
    const testSlotChosen = keeping ? slot(testSlot().trim()) : undefined;
    const job = { label: `Target test of ${module}`, phase: 'preparing' as const, closeWarning: CLOSE_WARNING };
    await working(job, '', async (work) => {
      batch(() => {
        setSaved(false);
        setResults([]);
        setReport(undefined);
        setArtifacts(undefined);
      });
      try {
        const result = await runEffectTargetTest(parsed, {
          binding: held.binding,
          capture: held.capture,
          source,
          devices: registry,
          checkTakes,
          publish: publishRun && { port: publishRun, onArtifacts: setArtifacts },
          project: {
            plan: { keep: keeping, testSlot: testSlotChosen, saveApproved: true, projectCarrier },
            journal: held.journal,
            onNotice: work.ask,
            onPhase: work.say,
            cancelRestore: work.stopped,
          },
          controls,
          signal: work.signal,
          playbackClock: held.playbackClock?.(work.signal),
          onStep: (step) => setResults((prior) => [...prior, step]),
        });
        setReport(result);
      } catch (cause) {
        const left = await projectLeft(held);
        if (left) throw new Error(`${left} ${errorText(cause)}`, { cause });
        if (!work.signal.aborted) throw cause;
        return;
      }
      const left = await projectLeft(held);
      if (left) throw new Error(left);
    });
  }

  async function install() {
    const port = target().provision;
    const plan = settled(setup);
    if (!port || !plan?.ok || !plan.needed.length || locked()) return;
    const job = { label: `Install modules for ${module}`, phase: 'preparing' as const };
    await working(job, 'Did not install the modules.', async ({ signal }) => {
      try {
        await provision(port, [...plan.ids, module], plan.needed, signal);
      } catch (cause) {
        if (!signal.aborted) throw cause;
      }
    });
  }

  /** Loads the original project that an earlier run left. */
  async function restore() {
    if (locked()) return;
    const held = target();
    const job = { label: 'Restore project', phase: 'restoring' as const, closeWarning: CLOSE_WARNING };
    await working(job, '', async (work) => {
      try {
        await restorePendingProject(await held.binding.session(), registry, held.journal, {
          signal: AbortSignal.any([work.signal, work.stopped]),
          onNotice: work.ask,
        });
      } catch (cause) {
        const left = await projectLeft(held);
        throw left ? new Error(`${left} ${errorText(cause)}`, { cause }) : cause;
      }
    });
  }

  async function saveReport(current: TargetReport) {
    setError('');
    const { takes, ...body } = current;
    const summary = takes ? { ...body, takes: { dry: withoutPcm(takes.dry), wet: withoutPcm(takes.wet) } } : body;
    const stem = current.module.replace(/[^a-z0-9_-]+/gi, '-');
    try {
      await target().saveWav(
        new TextEncoder().encode(JSON.stringify(summary, null, 2) + '\n'),
        `${stem}-target-test.json`,
      );
    } catch (cause) {
      setError(`Did not save the target report. ${errorText(cause)}`);
    }
  }

  async function openFolder(folder: string) {
    try {
      await target().openRunFolder?.(folder.split(/[\\/]/).pop() ?? '');
    } catch (cause) {
      setError(errorText(cause));
    }
  }

  return {
    locked,
    reading,
    error: () => scenario()?.error ?? error(),
    scripts,
    listing: () => catalog.loading,
    listError: () => settled(catalog)?.error,
    selected,
    select,
    opened,
    open,
    scenario: () => scenario()?.parsed,
    setup: () => settled(setup),
    checkingSetup: () => setup.state === 'pending',
    /** The device's modules are being read again. */
    rereadingSetup: () => setup.loading,
    install,
    pending: () => settled(pending),
    rereadingPending: () => pending.loading,
    restore,
    recheck,
    original: () => settled(original),
    readingOriginal: () => original.state === 'pending',
    saveable,
    saved,
    setSaved,
    rereadingOriginal: () => original.loading,
    keep,
    setKeep,
    testSlot,
    setTestSlot,
    canRun,
    run,
    results,
    report,
    saveReport,
    artifacts,
    openFolder,
    canOpenFolder: () => !!target().openRunFolder,
  };
}

export type TargetTestRun = ReturnType<typeof createTargetTest>;
