// @vitest-environment happy-dom
// A view whose code loads on its first show (apps/desktop/ui/src/layout/deferred-view.tsx). The test holds the import, so the order of the
// move and the arrival of the code is fixed.
import { createSignal, Show, type Component } from 'solid-js';
import { render } from 'solid-js/web';
import { expect, test } from 'vitest';
import { deferredView } from '../../src/layout/deferred-view';

test('a view that moves to the other side while its code loads shows there when the code has come', async () => {
  let arrive!: (module: { default: Component<{ name: string }> }) => void;
  const code = new Promise<{ default: Component<{ name: string }> }>((resolve) => {
    arrive = resolve;
  });
  const [left, setLeft] = createSignal(true);
  const [right, setRight] = createSignal(false);
  const host = document.createElement('div');
  const dispose = render(() => {
    const View = deferredView(() => code, 'Opening view…');
    const sides = (
      <div>
        <div>
          <Show when={left()}>
            <View name="left view" />
          </Show>
        </div>
        <div>
          <Show when={right()}>
            <View name="right view" />
          </Show>
        </div>
      </div>
    ) as HTMLElement;
    return sides;
  }, host);
  // as the dock does it: the right side is made while the left view still stands
  setRight(true);
  setLeft(false);
  expect(host.textContent).toBe('Opening view…');

  arrive({ default: (props) => (<p>{props.name}</p>) as HTMLElement });
  await code;
  // the queued steps of the load, not a time
  await new Promise<void>((done) => {
    setTimeout(done);
  });
  expect(host.textContent).toBe('right view');
  dispose();
});
