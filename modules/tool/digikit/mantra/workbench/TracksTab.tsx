import { Show, onCleanup, onMount } from 'solid-js';
import type { ModulePageProps } from '@digi/module-ui';
import { Button, ErrorLine } from '@digi/module-ui/ui';
import { realClock } from './clock';
import { Mantra } from './gen/mantra_pb.js';
import { loadInterpreter } from './script-editor/interpreter';
import { MantraStore } from './mantra-store';
import TrackDetails from './TrackDetails';
import TrackList from './TrackList';

/** The tracks of the device and the settings of the selected one. */
export default function TracksTab(props: ModulePageProps) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const store = new MantraStore({ service: props.client.service(Mantra), clock: realClock, live: props.client.live, interpreter: loadInterpreter });
  onMount(() => void store.open());
  onCleanup(() => store.close());

  return (
    <div class="mt-page">
      <Show
        when={store.status() === 'ready'}
        fallback={
          <div class="mt-wait">
            <Show when={store.status() === 'failed'} fallback={<p role="status">Reading the tracks…</p>}>
              <ErrorLine message={store.failure()} />
              <Button onClick={() => void store.open()}>Try again</Button>
            </Show>
          </div>
        }
      >
        <TrackList store={store} />
        <div class="mt-right">
          <Show when={store.lost()}>
            <ErrorLine message="The device stopped answering. The page keeps trying." />
          </Show>
          <Show when={!store.tracks().some((view) => view.on)}>
            <p class="mt-begin" role="status">
              Nothing is on yet. Switch a track on, then choose how it should play. Mantra then decides which of its trigs play.
            </p>
          </Show>
          <Show when={store.track()} fallback={<p class="mt-hint">Choose a track to see its settings.</p>}>
            {(view) => <TrackDetails store={store} view={view()} />}
          </Show>
        </div>
      </Show>
    </div>
  );
}
