// The owner of the target test in the recording: the script, what the device needs first, the projects, the run that
// goes on and its report. It is idle, installing, running or restoring; the views only show it.
import { batch, createMemo, createResource, createSignal, onCleanup } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { CaptureSource, EffectTake } from '@digi/workbench-core/audition/capture.ts';
import { runEffectTargetTest, type TargetArtifacts } from '@digi/workbench-core/audition/effect-target-test.ts';
import { flowModules, planProvision, provision } from '@digi/workbench-core/audition/provision.ts';
import {
  defaultSendScenario,
  parseTargetScenario,
  TARGET_SCRIPT_LIMIT,
} from '@digi/workbench-core/audition/target-scenario.ts';
import { currentProject, restorePendingProject } from '@digi/workbench-core/audition/test-project.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { panels } from '@digi/workbench-core/data/faceplates.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import type { RecordingSession } from '../recording-session';

export type TargetReport = Awaited<ReturnType<typeof runEffectTargetTest>>;
export type StepResult = TargetReport['steps'][number];
type Script = { name: string; text: string };
type Phase = 'idle' | 'reading' | 'installing' | 'running' | 'restoring';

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

export function createTargetTest(session: RecordingSession, source: () => CaptureSource) {
  const { target, module } = session;
  const lifetime = new AbortController();
  onCleanup(() => lifetime.abort());
  let cancelWait: AbortController | undefined;

  const [phase, setPhase] = createSignal<Phase>('idle');
  const [error, setError] = createSignal('');
  const [notice, setNotice] = createSignal<string>();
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
      return { scripts: (await target.listScenarios?.(module)) ?? [] };
    } catch (cause) {
      return { scripts: [], error: `Target scripts did not list. ${errorText(cause)}` };
    }
  });
  const [pending, { refetch: recheckPending }] = createResource(() => target.journal.read());
  // The original project is the one the device has loaded: shown with its name, never typed.
  const [original, { refetch: recheckOriginal }] = createResource(async () => {
    try {
      return await currentProject(await target.binding.session(), registry);
    } catch {
      return undefined;
    }
  });
  // The flow's modules and the module under test: current and loaded, or the user is asked before they are installed.
  const [setup, { refetch: recheckSetup }] = createResource(
    () => target.provision,
    async (port) => {
      try {
        const rows = await port.rows();
        const flow = flowModules(rows);
        if (!flow.ok) return flow;
        const plan = planProvision(rows, [...flow.ids, module]);
        return plan.ok ? { ...plan, ids: flow.ids, carrier: flow.carrier } : plan;
      } catch (cause) {
        return { ok: false as const, error: `Device modules did not read. ${errorText(cause)}` };
      }
    },
  );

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
    if (!target.provision) return true;
    const plan = settled(setup);
    return !!plan?.ok && plan.needed.length === 0;
  };
  // Empty: the flow picks the highest empty slot; a typed slot must be valid (the flow refuses an occupied one).
  const slotValid = () => !keep() || testSlot().trim() === '' || slot(testSlot().trim()) !== undefined;
  // The current project has a slot of its own that the flow can save to.
  const saveable = () => (settled(original)?.slot ?? -1) >= 0;
  const canRun = () =>
    setupReady() &&
    !setup.loading &&
    !original.loading &&
    pending.state === 'ready' &&
    phase() === 'idle' &&
    !!scenario()?.parsed &&
    slotValid() &&
    saveable() &&
    saved() &&
    !settled(pending) &&
    !session.busy();

  function select(script: string) {
    batch(() => {
      setSelected(script);
      setResults([]);
      setReport(undefined);
      setError('');
    });
  }

  async function open(file: File) {
    if (session.busy() || phase() !== 'idle') return;
    select('file');
    setOpened(undefined);
    setPhase('reading');
    try {
      if (!/\.toml$/i.test(file.name)) throw new Error('Choose a .toml target script.');
      if (file.size > TARGET_SCRIPT_LIMIT) throw new Error('Target scenario exceeds 64 KiB.');
      const text = await file.text();
      if (!lifetime.signal.aborted) setOpened({ name: file.name, text });
    } catch (cause) {
      if (!lifetime.signal.aborted) setError(`Did not open the script. ${errorText(cause)}`);
    } finally {
      if (!lifetime.signal.aborted) setPhase('idle');
    }
  }

  /** One step that has the target to itself; `what` starts the message of a failure. */
  async function holding(next: Phase, what: string, work: () => Promise<void>) {
    const release = session.claim();
    if (!release) return;
    cancelWait = new AbortController();
    batch(() => {
      setPhase(next);
      setError('');
    });
    try {
      await work();
    } catch (cause) {
      if (!lifetime.signal.aborted) setError(what ? `${what} ${errorText(cause)}` : errorText(cause));
    } finally {
      batch(() => {
        setPhase('idle');
        setNotice(undefined);
        release(!!error());
      });
      if (next === 'installing') void recheckSetup();
      void recheckPending();
      void recheckOriginal();
    }
  }

  async function run() {
    const parsed = scenario()?.parsed;
    if (!parsed || !canRun()) return;
    const { checkTakes, publishRun } = target;
    if (!checkTakes) return void setError('This host cannot run target test checks.');
    const flow = settled(setup);
    const projectCarrier = flow?.ok ? flow.carrier : undefined;
    if (!projectCarrier) return void setError('Project service module not found. The library is not readable here.');
    const keeping = keep();
    const testSlotChosen = keeping ? slot(testSlot().trim()) : undefined;
    await holding('running', '', async () => {
      batch(() => {
        setSaved(false);
        setResults([]);
        setReport(undefined);
        setArtifacts(undefined);
      });
      const signal = lifetime.signal;
      const result = await runEffectTargetTest(parsed, {
        binding: target.binding,
        capture: target.capture,
        source: source(),
        devices: registry,
        checkTakes,
        publish: publishRun && { port: publishRun, onArtifacts: setArtifacts },
        project: {
          plan: { keep: keeping, testSlot: testSlotChosen, saveApproved: true, projectCarrier },
          journal: target.journal,
          onNotice: setNotice,
          cancelRestore: cancelWait!.signal,
        },
        controls,
        signal,
        playbackClock: target.playbackClock?.(signal),
        onStep(step) {
          if (!signal.aborted) setResults((prior) => [...prior, step]);
        },
      });
      if (!signal.aborted) setReport(result);
    });
  }

  async function install() {
    const port = target.provision;
    const plan = settled(setup);
    if (!port || !plan?.ok || !plan.needed.length) return;
    await holding('installing', 'Device setup failed.', () => provision(port, [...plan.ids, module], plan.needed));
  }

  /** Loads the original project that an earlier run left. */
  const restore = () =>
    holding('restoring', 'Did not restore the original project.', async () => {
      await restorePendingProject(await target.binding.session(), registry, target.journal, {
        signal: AbortSignal.any([lifetime.signal, cancelWait!.signal]),
        onNotice: setNotice,
      });
    });

  async function saveReport(current: TargetReport) {
    setError('');
    const { takes, ...body } = current;
    const summary = takes ? { ...body, takes: { dry: withoutPcm(takes.dry), wet: withoutPcm(takes.wet) } } : body;
    const stem = current.module.replace(/[^a-z0-9_-]+/gi, '-');
    try {
      await target.saveWav(
        new TextEncoder().encode(JSON.stringify(summary, null, 2) + '\n'),
        `${stem}-target-test.json`,
      );
    } catch (cause) {
      if (!lifetime.signal.aborted) setError(`Did not save the target report. ${errorText(cause)}`);
    }
  }

  async function openFolder(folder: string) {
    try {
      await target.openRunFolder?.(folder.split(/[\\/]/).pop() ?? '');
    } catch (cause) {
      setError(errorText(cause));
    }
  }

  return {
    session,
    phase,
    error: () => scenario()?.error ?? error(),
    notice,
    /** Stops the wait that the notice describes. */
    stopWaiting: () => cancelWait?.abort(),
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
    canOpenFolder: () => !!target.openRunFolder,
  };
}

export type TargetTestRun = ReturnType<typeof createTargetTest>;
