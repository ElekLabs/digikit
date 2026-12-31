import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import type { RecordingSession } from './recording-session';
import TakeReview from './TakeReview';

/** The dry and wet takes made by hand. */
export default function ManualTakes(props: { session: RecordingSession }) {
  const takes = () => props.session.takes;
  const locked = () => props.session.test.locked();
  return (
    <section aria-label="Dry and wet takes">
      <h4>Dry and wet takes</h4>
      <p>One Track 1 sound for both. Dry: send 0. Wet: send up.</p>
      <div class="dsp-actions dsp-run">
        <label>
          <input
            type="checkbox"
            checked={takes().prepared()}
            disabled={locked()}
            onChange={(event) => takes().setPrepared(event.currentTarget.checked)}
          />
          Use a test project. Stop playback. Set record off.
        </label>
        <Button disabled={!takes().prepared() || locked()} onClick={() => void takes().record('dry')}>
          Record dry
        </Button>
        <Button disabled={!takes().prepared() || !takes().dry() || locked()} onClick={() => void takes().record('wet')}>
          Record wet
        </Button>
      </div>
      <Show when={takes().error()}>
        {(error) => (
          <p class="dsp-fail" role="alert">
            {error()}
          </p>
        )}
      </Show>
      <Show when={!locked()}>
        <TakeReview
          speaker={props.session.speaker}
          dry={takes().dry()}
          wet={takes().wet()}
          save={(take, kind) => void takes().save(take, kind)}
        />
      </Show>
    </section>
  );
}
