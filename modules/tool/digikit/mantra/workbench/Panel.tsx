import { Show, onCleanup, onMount } from 'solid-js';
import type { ModulePageProps } from '@digi/module-ui';
import { Button, ErrorLine } from '@digi/module-ui/ui';
import { realClock } from './clock';
import { Mantra } from './gen/mantra_pb.js';
import { MantraStore } from './mantra-store';
import TrackDetails from './TrackDetails';
import TrackList from './TrackList';
import './mantra.css';

/** Mantra's tracks: a list on the left, the selected track's settings and its next passes on the right. */
export default function Panel(props: ModulePageProps) {
  // oxlint-disable-next-line solid/reactivity -- the client belongs to the page and does not change while it is open
  const store = new MantraStore({ service: props.client.service(Mantra), clock: realClock });
  const shown = () => {
    store.setVisible(!document.hidden);
  };
  onMount(() => {
    document.addEventListener('visibilitychange', shown);
    shown();
    void store.open();
  });
  onCleanup(() => {
    document.removeEventListener('visibilitychange', shown);
    store.close();
  });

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
              Nothing is on yet. Switch a track on, then choose how it should play. Mantra then decides which of its steps play.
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
