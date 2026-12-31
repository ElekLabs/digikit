// The owner of the recording of one module on one target: its claim on the target and the dry and wet takes made by
// hand. One claim at a time: a take and a target test do not run together.
import { batch, createSignal, type Signal } from 'solid-js';
import { errorText } from '@digi/error-text';
import { captureEffectTake, type CaptureSource, type EffectTake } from '@digi/workbench-core/audition/capture.ts';
import { deviceOfInfoPort, registry } from '@digi/workbench-core/data/device-profiles.ts';
import { panels } from '@digi/workbench-core/data/faceplates.ts';
import type { RecordingTarget } from './recording-target';
import { takeMedia } from './take-media';

export type TakeKind = 'dry' | 'wet';
export type Take = { take: EffectTake; media: ReturnType<typeof takeMedia> };

export const namedTake = (take: EffectTake): Take => ({ take, media: takeMedia(take) });

/** The key that plays the sound of Track 1 on the target that answered. */
const triggerKey = (info: { port: string }, name: string) => {
  const device = deviceOfInfoPort(info.port);
  if (!device || name !== 'TRIG 1') return undefined;
  return panels[registry.get(device).id]?.keys.find((key) => key.style === 'trig' && key.legend === '1')?.code;
};

/** Whether two takes are of the same firmware and send routing. */
const comparable = (a: EffectTake, b: EffectTake) =>
  a.port === b.port && a.fw_id === b.fw_id && a.image_id === b.image_id && a.module === b.module && a.row === b.row;

export function createRecordingSession(
  target: RecordingTarget,
  module: string,
  /** Shared with the page, which shows it outside the recording. */
  claimed: Signal<boolean>,
) {
  const [busy, setBusy] = claimed;
  const [inputId, setInputId] = createSignal('');
  const [prepared, setPrepared] = createSignal(false);
  const [dry, setDry] = createSignal<Take>();
  const [wet, setWet] = createSignal<Take>();
  const [recording, setRecording] = createSignal<TakeKind>();
  const [error, setError] = createSignal('');

  /** Takes the target; the call that gives it back, or undefined while it is taken. */
  function claim() {
    if (busy()) return;
    setBusy(true);
    const quiet = target.quiet();
    return (failed?: boolean) => {
      quiet(failed);
      setBusy(false);
    };
  }

  /** The takes of another input cannot be compared: they go. */
  function chooseInput(id: string) {
    if (id === inputId()) return;
    batch(() => {
      setInputId(id);
      setPrepared(false);
      setDry(undefined);
      setWet(undefined);
    });
  }

  /** Records one take from `source`; `view` ends with the view that asked. */
  async function record(kind: TakeKind, source: CaptureSource, view: AbortSignal) {
    if (!prepared()) return;
    const baseline = dry();
    if (kind === 'wet' && !baseline) return;
    const release = claim();
    if (!release) return;
    batch(() => {
      setRecording(kind);
      setError('');
    });
    try {
      const take = await captureEffectTake(
        target.binding,
        target.capture,
        source,
        module,
        triggerKey,
        view,
        target.playbackClock?.(view),
      );
      target.binding.check();
      if (view.aborted) return;
      if (kind === 'wet' && baseline && !comparable(take, baseline.take)) {
        setDry(undefined);
        setWet(undefined);
        throw new Error('Firmware or send routing changed. Record Dry again.');
      }
      const next = namedTake(take);
      if (kind === 'dry') {
        setWet(undefined);
        setDry(next);
      } else setWet(next);
    } catch (cause) {
      if (!view.aborted) setError(errorText(cause));
    } finally {
      batch(() => {
        setRecording(undefined);
        release(!!error());
      });
    }
  }

  async function save(taken: Take, kind: TakeKind, view: AbortSignal) {
    setError('');
    const stem = taken.take.module.replace(/[^a-z0-9_-]+/gi, '-');
    try {
      await target.saveWav(taken.media.wav, `${stem}-${kind}.wav`);
    } catch (cause) {
      if (!view.aborted) setError(`Did not save the WAV. ${errorText(cause)}`);
    }
  }

  return { target, module, busy, claim, chooseInput, prepared, setPrepared, dry, wet, recording, error, record, save };
}

export type RecordingSession = ReturnType<typeof createRecordingSession>;
