// The owner of the dry and wet takes made by hand.
import { batch, createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import { captureEffectTake, type EffectTake } from '@digi/workbench-core/audition/capture.ts';
import { deviceOfInfoPort, registry } from '@digi/workbench-core/data/device-profiles.ts';
import { panels } from '@digi/workbench-core/data/faceplates.ts';
import type { Activity } from './activity';
import { captureSource, type RecordingTarget } from './recording-target';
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

export function createTakes(activity: Activity, target: () => RecordingTarget, module: string) {
  const [inputId, setInputId] = createSignal('');
  const [prepared, setPrepared] = createSignal(false);
  const [dry, setDry] = createSignal<Take>();
  const [wet, setWet] = createSignal<Take>();
  const [error, setError] = createSignal('');

  /** The takes of another input cannot be compared: they go. */
  function chooseInput(id: string) {
    if (id === inputId() || activity.busy()) return;
    batch(() => {
      setInputId(id);
      setPrepared(false);
      setDry(undefined);
      setWet(undefined);
    });
  }

  async function record(kind: TakeKind) {
    const held = target();
    const source = captureSource(held);
    const baseline = dry();
    if (!source || !prepared() || (kind === 'wet' && !baseline)) return;
    setError('');
    const options = {
      module,
      label: `Record ${kind} take of ${module}`,
      phase: 'preparing' as const,
      quiet: () => held.quiet(),
    };
    await activity
      .run(options, async ({ signal, say }) => {
        const capture: RecordingTarget['capture'] = {
          async start(from) {
            const id = await held.capture.start(from);
            say('recording');
            return id;
          },
          finish: (id, cancel) => held.capture.finish(id, cancel),
        };
        try {
          const take = await captureEffectTake(
            held.binding,
            capture,
            source,
            module,
            triggerKey,
            signal,
            held.playbackClock?.(signal),
          );
          held.binding.check();
          if (signal.aborted) return;
          if (kind === 'wet' && baseline && !comparable(take, baseline.take)) {
            setDry(undefined);
            setWet(undefined);
            throw new Error('Firmware or send routing changed. Record dry again.');
          }
          const next = namedTake(take);
          if (kind === 'dry') {
            setWet(undefined);
            setDry(next);
          } else setWet(next);
        } catch (cause) {
          if (!signal.aborted) throw cause;
        }
      })
      .catch((cause) => setError(errorText(cause)));
  }

  async function save(taken: Take, kind: TakeKind) {
    setError('');
    const stem = taken.take.module.replace(/[^a-z0-9_-]+/gi, '-');
    try {
      await target().saveWav(taken.media.wav, `${stem}-${kind}.wav`);
    } catch (cause) {
      setError(`Did not save the WAV. ${errorText(cause)}`);
    }
  }

  return { chooseInput, prepared, setPrepared, dry, wet, error, record, save };
}
