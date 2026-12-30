// @vitest-environment happy-dom
// The Train PGO row: what a user sees while a training runs and after it ends.
import { render } from 'solid-js/web';
import { expect, test, vi } from 'vitest';
import PgoTrainingSetting, { TRAINED_NOTE } from '../src/PgoTrainingSetting';

const open = (train: (target: string, onLine: (line: string) => void) => Promise<number>) => {
  const host = document.createElement('div');
  document.body.append(host);
  const dispose = render(() => <PgoTrainingSetting host={{ pgo: { train } }} />, host);
  return { host, dispose };
};
const button = (host: HTMLElement) => host.querySelector('button') as HTMLButtonElement;

test('a training of the chosen target shows its output, locks the row while it runs and ends with the restart note', async () => {
  let finish: (status: number) => void = () => {};
  const train = vi.fn((_target: string, onLine: (line: string) => void) => {
    onLine('phase host-build: 40 s');
    return new Promise<number>((resolve) => (finish = resolve));
  });
  const { host, dispose } = open(train);
  const select = host.querySelector('select') as HTMLSelectElement;
  select.value = 'dt2';
  select.dispatchEvent(new Event('change'));
  button(host).click();
  await vi.waitFor(() => expect(host.textContent).toContain('phase host-build: 40 s'));
  expect(train).toHaveBeenCalledWith('dt2', expect.any(Function));
  expect(button(host).disabled).toBe(true);
  finish(0);
  await vi.waitFor(() => expect(host.textContent).toContain(TRAINED_NOTE));
  expect(button(host).disabled).toBe(false);
  dispose();
});

test('a failed or refused training says so and gives no restart note', async () => {
  const failed = open(async () => 1);
  button(failed.host).click();
  await vi.waitFor(() => expect(failed.host.textContent).toContain('failed (exit 1)'));
  expect(failed.host.textContent).not.toContain(TRAINED_NOTE);
  failed.dispose();
  const refused = open(async () => {
    throw new Error('A PGO training is already running.');
  });
  button(refused.host).click();
  await vi.waitFor(() => expect(refused.host.textContent).toContain('already running'));
  refused.dispose();
});
