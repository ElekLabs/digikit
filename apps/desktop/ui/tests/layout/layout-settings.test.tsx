// @vitest-environment happy-dom
import { render } from 'solid-js/web';
import { expect, test } from 'vitest';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createCommandRouter } from '../../src/commands/command-router';
import { layoutActions } from '../../src/commands/layout-actions';
import { createLayout } from '../../src/layout/layout';
import LayoutSettings from '../../src/layout/LayoutSettings';

test('the pane toggles show the layout state and the key, and flip it through the router', () => {
  const layout = createLayout(memoryKeyValue());
  const router = createCommandRouter({ owners: layoutActions(layout), announce: () => {} });
  const host = document.createElement('div');
  const dispose = render(() => <LayoutSettings platform="macos" router={router} />, host);
  const boxes = () => [...host.querySelectorAll<HTMLInputElement>('input[type=checkbox]')];
  const keys = [...host.querySelectorAll('.keycaps')].map((caps) => caps.getAttribute('aria-label'));
  expect(keys).toEqual(['⌘0', '⌘J', '⌥⌘0']);
  expect(host.textContent).toContain('Sidebar');
  expect(host.textContent).toContain('Instruments');
  expect(host.textContent).toContain('Inspector');
  const flip = (box: HTMLInputElement) => box.dispatchEvent(new Event('change', { bubbles: true }));
  const open = layout.open();
  expect(boxes()[1].checked).toBe(open);
  flip(boxes()[1]);
  expect(layout.open()).toBe(!open);
  expect(boxes()[1].checked).toBe(!open);
  flip(boxes()[0]);
  expect(layout.sidebarOpen()).toBe(false);
  expect(boxes()[0].checked).toBe(false);
  dispose();
});
