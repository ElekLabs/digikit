// @vitest-environment happy-dom

import { expect, test, vi } from 'vitest';
import { render } from 'solid-js/web';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import StatusBar from '../src/shell/StatusBar';

const bar = (over: Record<string, unknown>) => {
  const onShowLog = vi.fn();
  const onShowPerformance = vi.fn();
  const onOpenFlash = vi.fn();
  const root = document.createElement('div');
  document.body.append(root);
  render(
    () => (
      <StatusBar
        isEmulator={false}
        inactive={false}
        label="Target"
        remoteAudio={null}
        dspOff={false}
        jobCount={1}
        statusMessage=""
        unreadErrors={0}
        onShowLog={onShowLog}
        onOpenFlash={onOpenFlash}
        onShowPgo={() => {}}
        onShowPerformance={onShowPerformance}
        {...(over as object)}
      />
    ),
    root,
  );
  return { root, onShowLog, onShowPerformance, onOpenFlash };
};
const job = (progress?: number) => ({
  id: 1,
  group: 'library' as const,
  label: 'Importing hello.dkmod',
  started: 0,
  progress,
});

test('a job shows a meter, its percent and +N only; the label is the tooltip; a click opens the Log', () => {
  const { root, onShowLog } = bar({ currentJob: job(0.42), jobCount: 3 });
  const el = root.querySelector('.job') as HTMLButtonElement;
  expect(el.textContent?.replace(/\s/g, '')).toBe('42%+2');
  expect(el.title).toBe('Importing hello.dkmod');
  expect(el.querySelector('.meter.indeterminate')).toBeNull();
  expect(el.getAttribute('aria-label')).toBe('Importing hello.dkmod, open the Log');
  el.click();
  expect(onShowLog).toHaveBeenCalledOnce();
});

test('a flash is shown before jobs that started earlier, and a click leads to the Firmware page', () => {
  const jobs = createJobs();
  const forever = () => new Promise<void>(() => {});
  void jobs.runJob('Importing hello.dkmod', { group: 'library' }, forever);
  void jobs.runJob('Booting firmware', { group: 'emulator' }, forever);
  void jobs.runJob('Flashing firmware', { group: 'target', writesFlash: true }, forever);
  const { root, onOpenFlash, onShowLog } = bar({ currentJob: jobs.currentJob(), jobCount: 3 });
  const el = root.querySelector('.job') as HTMLButtonElement;
  expect(el.getAttribute('aria-label')).toBe('Flashing firmware, open the Firmware page');
  el.click();
  expect(onOpenFlash).toHaveBeenCalledOnce();
  expect(onShowLog).not.toHaveBeenCalled();
});

test('a job without progress shows an indeterminate meter and no text', () => {
  const { root } = bar({ currentJob: job(undefined) });
  const el = root.querySelector('.job') as HTMLElement;
  expect(el.textContent).toBe('');
  expect(el.querySelector('.meter.indeterminate')).not.toBeNull();
});

const emulator = {
  isEmulator: true,
  rate: 0.444,
  underrunRate: 3,
  load: { cf: { real_pct: 41.2 }, dsp: { real_pct: 20, real_high_pct: 35 } },
};
const text = (el: Element | null) => el?.textContent?.replace(/\s+/g, ' ').trim();

test('the rate reads "0.44× real time" and the underruns are a rate; both open the Metrics view of Performance', () => {
  const { root, onShowPerformance } = bar(emulator);
  const buttons = [...root.querySelectorAll<HTMLButtonElement>('.reading')];
  expect(buttons.map(text)).toEqual(['0.44× real time', '3 underruns/min', 'CF 41%', 'DSP est. 20%']);
  buttons[0].click();
  buttons[1].click();
  expect(onShowPerformance.mock.calls).toEqual([['Metrics'], ['Metrics']]);
  expect(buttons[1].classList.contains('warn')).toBe(true);
});

test('the CF and DSP load open the utilization; a quiet audio path does not warn', () => {
  const { root, onShowPerformance } = bar({ ...emulator, underrunRate: 0 });
  const buttons = [...root.querySelectorAll<HTMLButtonElement>('.reading')];
  buttons[2].click();
  buttons[3].click();
  expect(onShowPerformance.mock.calls).toEqual([['Utilization'], ['Utilization']]);
  expect(text(buttons[1])).toBe('0 underruns/min');
  expect(buttons[1].classList.contains('warn')).toBe(false);
});

const errorButtons = (root: Element) =>
  [...root.querySelectorAll('button')].filter((b) => /error|^Log/.test(text(b) ?? ''));

test('unread errors make a button that opens the Log; without them there is none', () => {
  expect(errorButtons(bar({}).root)).toHaveLength(0);
  expect(errorButtons(bar({ unreadErrors: 1 }).root).map(text)).toEqual(['1 error']);
  const { root, onShowLog } = bar({ unreadErrors: 2 });
  const [button] = errorButtons(root);
  expect(text(button)).toBe('2 errors');
  button.click();
  expect(onShowLog).toHaveBeenCalledOnce();
});

test('while the emulator starts the real-time reading gives way to the phase', () => {
  const { root } = bar({ ...emulator, rate: 0, starting: 'starting the DSP' });
  expect(root.textContent).toContain('starting the DSP');
  expect(root.textContent).not.toContain('real time');
  expect(bar({ ...emulator, rate: 1.2 }).root.textContent).toContain('real time');
});

const building = { app: { state: 'ready' }, compiler: { state: 'building' } };

test('a background build is one meter that opens the Log, and none beside a job', () => {
  const { root, onShowLog } = bar({ assets: building });
  const meters = () => root.querySelectorAll<HTMLButtonElement>('.job');
  expect(meters()).toHaveLength(1);
  expect(meters()[0].getAttribute('aria-label')).toBe(meters()[0].title);
  meters()[0].click();
  expect(onShowLog).toHaveBeenCalledOnce();
  const busy = bar({ assets: building, currentJob: job(0.5) });
  expect(busy.root.querySelectorAll('.job')).toHaveLength(1);
});

test('a group that is not built stays visible as a failure does', () => {
  const { root } = bar({ assets: { app: { state: 'ready' }, compiler: { state: 'missing' } } });
  expect(root.querySelector('.reading.warn')).not.toBeNull();
});
