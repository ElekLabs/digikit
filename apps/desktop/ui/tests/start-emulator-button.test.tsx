// @vitest-environment happy-dom

import { expect, test, vi } from 'vitest';
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import StartEmulatorButton from '../src/emulator/StartEmulatorButton';

const show = (over: Partial<Parameters<typeof StartEmulatorButton>[0]> = {}, visible = true) => {
  const run = vi.fn();
  const root = document.createElement('div');
  document.body.append(root);
  // createComponent, not JSX: its result is typed
  render(
    () =>
      createComponent(StartEmulatorButton, {
        router: { state: () => ({ visible, enabled: true }), run },
        selected: true,
        lifecycle: 'stopped',
        cardHeld: false,
        ...over,
      }),
    root,
  );
  return { button: root.querySelector('button'), run };
};

test('a stopped, selected emulator offers Start, and a click runs the command', () => {
  const { button, run } = show();
  expect(button?.textContent).toBe('Start Emulator');
  button!.click();
  expect(run).toHaveBeenCalledWith('start-emulator');
});

test('no Start while running or starting, on hardware, with a held card, or where the command does not apply', () => {
  expect(show({ lifecycle: 'running' }).button).toBeNull();
  expect(show({ lifecycle: 'starting' }).button).toBeNull();
  expect(show({ selected: false }).button).toBeNull();
  expect(show({ cardHeld: true }).button).toBeNull();
  // no emulator section
  expect(show({}, false).button).toBeNull();
});
