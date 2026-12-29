// @vitest-environment happy-dom

import { expect, test } from 'vitest';
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createLog } from '../../src/log/log.ts';
import LogPanel, { type LogPanelProps } from '../../src/log/LogPanel';

const panel = () => {
  const { log, logWriter } = createLog(memoryKeyValue(), { shown: () => true, show: () => {} });
  const follow = {
    status: () => ({}),
    modules: () => ({ emulator: [], device: [] }),
    config: () => ({}),
    logcfg: () => ({}),
    cardlog: () => ({}),
  } as unknown as LogPanelProps['follow'];
  const root = document.createElement('div');
  document.body.append(root);
  // createComponent, not JSX: its result is typed
  render(
    () =>
      createComponent(LogPanel, {
        host: {} as LogPanelProps['host'],
        follow,
        log,
        emulatorRunning: () => false,
        devicePort: () => undefined,
      }),
    root,
  );
  const button = (name: string) => [...root.querySelectorAll('button')].find((b) => b.textContent.trim() === name);
  return { root, log, logWriter, button };
};

test('the Show filter names its four choices', () => {
  const { root } = panel();
  const options = root.querySelectorAll('select[aria-label="Show"] option');
  expect([...options].map((o) => o.textContent)).toEqual([
    'Errors only',
    'Warnings and above',
    'Info and above',
    'All',
  ]);
});

test('hidden entries are counted, and Show all shows them', () => {
  const { root, log, logWriter, button } = panel();
  logWriter.logEvent('card', 'info', 'Card attached');
  expect(root.textContent).not.toContain('hidden by the filter');
  logWriter.logEvent('card', 'debug', 'first');
  expect(root.textContent).toContain('1 entry hidden by the filter');
  logWriter.logEvent('card', 'debug', 'second');
  expect(root.textContent).toContain('2 entries hidden by the filter');
  button('Show all')!.click();
  expect(log.show()).toBe('debug');
  expect(root.querySelector<HTMLSelectElement>('select[aria-label="Source"]')!.value).toBe('all');
  expect(root.textContent).not.toContain('hidden by the filter');
});
