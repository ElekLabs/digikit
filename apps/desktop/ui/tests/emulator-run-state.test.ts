import { createRoot } from 'solid-js';
import { expect, test } from 'vitest';
import { createRunState } from '../src/emulator/run-state';
import { snapshot } from './fixtures/firmware-harness';

const status = snapshot.status;

test('overlapping loads claim nothing until the controller reports an image', () =>
  createRoot((dispose) => {
    const run = createRunState();
    run.running(status);
    run.booting();
    run.booting();
    expect(run.loaded()).toBe(false);
    run.running(status);
    expect(run.status()).toBe(status);
    dispose();
  }));

test('a read of the controller after a failed stop ends running or stopped, never stopping', () =>
  createRoot((dispose) => {
    const run = createRunState();
    run.running(status);
    run.stopping();
    run.reconciling();
    run.running(status);
    expect(run.loaded()).toBe(true);
    run.stopping();
    run.reconciling();
    run.stopped();
    expect(run.state().kind).toBe('stopped');
    dispose();
  }));
