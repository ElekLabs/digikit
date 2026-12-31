import { Show, onCleanup } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import type { CaptureSource } from '@digi/workbench-core/audition/capture.ts';
import type { RecordingSession } from './recording-session';
import TakeReview from './TakeReview';

/** The dry and wet takes made by hand. */
export default function ManualTakes(props: { session: RecordingSession; source: CaptureSource }) {
  const view = new AbortController();
  onCleanup(() => view.abort());
  const record = (kind: 'dry' | 'wet') => void props.session.record(kind, props.source, view.signal);
  return (
    <section aria-label="Dry and wet takes">
      <h4>Dry and wet takes</h4>
      <p>Use one Track 1 sound for both. Dry: send 0. Wet: set the send.</p>
      <div class="dsp-actions dsp-run">
        <label>
          <input
            type="checkbox"
            checked={props.session.prepared()}
            disabled={props.session.busy()}
            onChange={(event) => props.session.setPrepared(event.currentTarget.checked)}
          />
          Scratch project ready. Transport stopped. Record off.
        </label>
        <Button disabled={!props.session.prepared() || props.session.busy()} onClick={() => record('dry')}>
          Record Dry
        </Button>
        <Button
          disabled={!props.session.prepared() || !props.session.dry() || props.session.busy()}
          onClick={() => record('wet')}
        >
          Record Wet
        </Button>
      </div>
      <Show when={props.session.recording()}>{(kind) => <p role="status">Recording {kind()}…</p>}</Show>
      <Show when={props.session.error()}>
        {(error) => (
          <p class="dsp-fail" role="alert">
            {error()}
          </p>
        )}
      </Show>
      <Show when={!props.session.busy()}>
        <TakeReview
          dry={props.session.dry()}
          wet={props.session.wet()}
          save={(take, kind) => void props.session.save(take, kind, view.signal)}
        />
      </Show>
    </section>
  );
}
