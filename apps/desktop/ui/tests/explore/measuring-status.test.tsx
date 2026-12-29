// @vitest-environment happy-dom
// The status bar's "Measuring", over a real `LiveRun` with a made-up source.
import { createComponent } from 'solid-js';
import { render } from 'solid-js/web';
import { expect, test, vi } from 'vitest';
import MeasuringStatus from '../../src/live/MeasuringStatus';
import { fakeRunning } from './running-fixture';

test('it shows while something measures, wherever it was started, and stops it', async () => {
  const live = fakeRunning('demo');
  await live.run.start();
  const root = document.body.appendChild(document.createElement('div'));
  const dispose = render(() => createComponent(MeasuringStatus, { run: live.run }), root);
  expect(root.textContent).toContain('Measuring');

  root.querySelector('button')!.click();
  await vi.waitFor(() => expect(live.run.state()).toEqual({ name: 'idle' }));
  expect(root.textContent).toBe('');

  await live.run.start();
  expect(root.textContent).toContain('Measuring');
  live.world.subject = 'the target, restarted';
  await live.run.subjectChanged();
  expect(root.textContent).toBe('');
  dispose();
});
