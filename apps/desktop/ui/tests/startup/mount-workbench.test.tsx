// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';

// the shell is the app's whole module graph (it needs built packages): this test is of the startup ordering, not of the shell
vi.mock('../../src/WorkbenchShell', () => ({ default: () => null }));
vi.mock('@digi/workbench-core/ui/transfer/AppProvider.tsx', () => ({ default: () => null }));

import { mountWorkbench } from '../../src/startup/mount-workbench';

it('shows a failed start in the loading screen with Reload, and stands the early catcher down once mounted', async () => {
  document.body.innerHTML = '<div id="app"><div class="boot"><span class="boot-mark">Starting…</span></div></div>';
  const done = vi.fn();
  (window as { dkBootDone?: () => void }).dkBootDone = done;
  mountWorkbench(() => Promise.reject(new Error('edition down')));
  // mounted before the environment settles: the page's catcher is released at once, the splash stays
  expect(done).toHaveBeenCalledTimes(1);
  expect(document.querySelector('.boot-mark')?.textContent).toBe('Starting…');
  await vi.waitFor(() => expect(document.querySelector('[role="alert"]')?.textContent).toContain('edition down'));
  expect([...document.querySelectorAll('.boot-actions button')].map((b) => b.textContent)).toEqual(['Copy', 'Reload']);
});
