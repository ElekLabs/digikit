// A view whose code loads on its first show, for a view that can move while it loads (the dock's panels). The load belongs to whoever calls
// `deferredView`, which outlives the places that show the view; each place only shows the result. Solid's `lazy` gives the load to the first
// place that shows the view: when that one goes first, a second one already there waits for ever.
// Host tests: tests/layout/deferred-view.test.tsx.
import { createResource, createSignal, Show, type Component } from 'solid-js';
import { Dynamic } from 'solid-js/web';

export function deferredView<P extends object>(
  load: () => Promise<{ default: Component<P> }>,
  opening: string,
): Component<P> {
  const [wanted, setWanted] = createSignal(false);
  const [code] = createResource(wanted, load);
  // no read while the load runs: a read would make a Suspense boundary above wait for it. A load that failed throws on the read.
  const view = () => (code.state === 'ready' || code.state === 'errored' ? code().default : undefined);
  return (props) => {
    setWanted(true);
    return (
      <Show when={view()} fallback={<p role="status">{opening}</p>}>
        {(View) => <Dynamic component={View()} {...props} />}
      </Show>
    );
  };
}
