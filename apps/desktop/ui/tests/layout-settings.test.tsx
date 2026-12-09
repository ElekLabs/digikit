// @vitest-environment happy-dom
import { render } from 'solid-js/web';
import { createSignal } from 'solid-js';
import { expect, test } from 'vitest';
import { createDock } from '../src/dock';
import LayoutSettings from '../src/LayoutSettings';

test('the pane toggles show the dock state and the key, and flip the dock', () => {
  const state = new Map<string, string>();
  const dock = createDock({ get: (k) => state.get(k) ?? null, set: (k, v) => void state.set(k, v) });
  const [sidebar, setSidebar] = createSignal(true);
  const host = document.createElement('div');
  const dispose = render(
    () => (
      <LayoutSettings
        platform="macos"
        panes={{ sidebar: sidebar(), instruments: dock.open(), inspector: dock.inspectorOpen() }}
        toggle={(id) =>
          id === 'sidebar' ? setSidebar(!sidebar()) : id === 'instruments' ? dock.toggle() : dock.toggleInspector()
        }
        use={() => {}}
        reset={() => {}}
      />
    ),
    host,
  );
  const boxes = () => [...host.querySelectorAll<HTMLInputElement>('input[type=checkbox]')];
  const keys = [...host.querySelectorAll('.keycaps')].map((caps) => caps.getAttribute('aria-label'));
  expect(keys).toEqual(['⌘0', '⌘J', '⌥⌘0']);
  expect(host.textContent).toContain('Sidebar');
  expect(host.textContent).toContain('Instruments');
  expect(host.textContent).toContain('Inspector');
  const flip = (box: HTMLInputElement) => box.dispatchEvent(new Event('change', { bubbles: true }));
  const open = dock.open();
  expect(boxes()[1].checked).toBe(open);
  flip(boxes()[1]);
  expect(dock.open()).toBe(!open);
  expect(boxes()[1].checked).toBe(!open);
  flip(boxes()[0]);
  expect(sidebar()).toBe(false);
  expect(boxes()[0].checked).toBe(false);
  dispose();
});
