// The audio analyzer's one feed: the capture stream and the worker that turns PCM into a frame (scope, spectrum, meters). The Scope and the
// Spectrum views (AnalyzerPanel.tsx) read it, so showing both at once is still one stream and one worker. It runs only while a pane shows
// one of them (`active`) and follows the selected target. Host tests: tests/analyzer-feed.test.ts.
import { createEffect, createSignal, on, onCleanup, untrack, type Accessor } from 'solid-js';
import type { AnalyzerHost } from '@digi/workbench-core/host/host.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { WorkerFactory, WorkerPort } from '@digi/workbench-core/workers.ts';
import { FFT_SIZE, type AnalyzerInput, type AnalyzerResult } from './frame';
import { createAnalyzerStream, type AnalyzerStatus } from './stream';
import { errorText } from '@digi/error-text';

function pcmTail(samples: number[], count: number) {
  return Float32Array.from(samples.slice(samples.length - count), (value) => (Number.isFinite(value) ? value : 0));
}

export function createAnalyzerFeed(options: {
  host: AnalyzerHost;
  workers: WorkerFactory<'analyzer'>;
  target: Accessor<Target>;
  /** A pane shows Scope or Spectrum. */
  active: Accessor<boolean>;
}) {
  const [status, setStatus] = createSignal<AnalyzerStatus>(
    { kind: 'pending' },
    { equals: (before, after) => before.kind === after.kind && before.kind !== 'error' },
  );
  const [trigger, setTrigger] = createSignal(true);
  const [hold, setHold] = createSignal(false);
  const [heldRevision, setHeldRevision] = createSignal(0);
  const [live, setLive] = createSignal<AnalyzerResult | null>(null);
  /** Counts the times the display was cleared (another source, a new generation, no audio): a view drops its frozen plot and cursor. */
  const [clears, setClears] = createSignal(0);
  let revision = 0;
  let generation: number | undefined;
  let rate: number | undefined;
  let busy = false;
  let worker: WorkerPort | undefined;

  function clearDisplay() {
    revision++;
    setLive(null);
    setClears((n) => n + 1);
  }

  const stream = createAnalyzerStream(
    untrack(() => options.host),
    (_, pcm) => {
      if (!worker) return;
      if (generation !== pcm.generation || rate !== pcm.rate) {
        generation = pcm.generation;
        rate = pcm.rate;
        clearDisplay();
      }
      const count = Math.min(FFT_SIZE, pcm.left.length, pcm.right.length);
      const left = pcmTail(pcm.left, count);
      const right = pcmTail(pcm.right, count);
      const message: AnalyzerInput = {
        revision,
        rate: pcm.rate,
        left,
        right,
        trigger: trigger(),
        hold: hold(),
        holdRevision: heldRevision(),
      };
      busy = true;
      worker.postMessage(message, [left.buffer, right.buffer]);
    },
    () => !!worker && !busy,
    (update) => {
      if ((update.kind === 'waiting' || update.kind === 'error') && status().kind !== update.kind) clearDisplay();
      setStatus(update);
    },
  );

  function stop() {
    revision++;
    stream.select(null);
    worker?.terminate();
    worker = undefined;
    busy = false;
  }

  function workerFailed(message: string) {
    stop();
    clearDisplay();
    setStatus({ kind: 'error', message });
  }

  const source = () => {
    const target = options.target();
    return [options.active(), target.kind, target.kind === 'midi' ? target.port : ''] as const;
  };
  createEffect(
    on(source, ([active, kind]) => {
      generation = undefined;
      rate = undefined;
      clearDisplay();
      if (!active) {
        stop();
        setStatus({ kind: 'pending' });
        return;
      }
      try {
        if (kind !== 'none' && !worker) {
          worker = options.workers.create('analyzer');
          worker.onmessage = ({ data }: MessageEvent<AnalyzerResult>) => {
            busy = false;
            if (data.revision !== revision) return;
            setLive(data);
          };
          worker.onerror = (error) => workerFailed(error.message);
        }
        stream.select(kind === 'none' ? null : kind === 'midi' ? 'remote' : 'emulator');
      } catch (error) {
        workerFailed(errorText(error));
      }
    }),
  );
  onCleanup(stop);

  return {
    status,
    live,
    clears,
    trigger,
    setTrigger,
    hold,
    setHold,
    heldRevision,
    /** Peak hold starts again from the next frame. */
    restartHold: () => setHeldRevision((before) => before + 1),
  };
}

export type AnalyzerFeed = ReturnType<typeof createAnalyzerFeed>;
