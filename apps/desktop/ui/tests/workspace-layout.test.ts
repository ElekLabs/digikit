// The layout of the open workspace (apps/desktop/ui/src/workspace-layout.ts): read when a workspace opens, written quietly after a pause.
import { createRoot, createSignal } from 'solid-js';
import { afterEach, expect, test, vi } from 'vitest';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createDock } from '../src/dock.ts';
import { LAYOUT_WRITE_MS, bindWorkspaceLayout } from '../src/workspace-layout.ts';

afterEach(() => vi.useRealTimers());

function setup(files: Record<string, unknown> = {}) {
  vi.useFakeTimers();
  const dock = createDock(memoryKeyValue());
  const written: [string, unknown][] = [];
  const host = {
    readLayout: vi.fn(async (root: string) => files[root] ?? null),
    writeLayout: vi.fn(async (root: string, layout: unknown) => {
      written.push([root, layout]);
    }),
  };
  const report = vi.fn();
  const [root, setRoot] = createSignal<string | undefined>(undefined);
  const dispose = createRoot((dispose) => {
    bindWorkspaceLayout({ host, dock, root, report });
    return dispose;
  });
  return { dock, host, written, report, setRoot, dispose };
}

const layoutWith = (instrument: 'Scope' | 'Performance') => {
  const dock = createDock(memoryKeyValue());
  dock.show(instrument);
  return dock.layout();
};

test('an opened workspace takes the layout of its file; one without a file takes the default', async () => {
  const { dock, setRoot, dispose } = setup({ '/a': layoutWith('Scope') });
  setRoot('/a');
  await vi.advanceTimersByTimeAsync(0);
  expect(dock.shows('Scope')).toBe(true);
  dock.saveDefault();
  dock.show('Log');
  setRoot('/b');
  await vi.advanceTimersByTimeAsync(0);
  expect(dock.shows('Scope')).toBe(true);
  dispose();
});

test('a change is written once, a second after the last one; a layout just read is not written back', async () => {
  const { dock, written, setRoot, dispose } = setup({ '/a': layoutWith('Scope') });
  setRoot('/a');
  await vi.advanceTimersByTimeAsync(LAYOUT_WRITE_MS * 2);
  expect(written).toEqual([]);
  dock.show('Performance');
  await vi.advanceTimersByTimeAsync(LAYOUT_WRITE_MS - 1);
  dock.setHeight(300);
  await vi.advanceTimersByTimeAsync(LAYOUT_WRITE_MS - 1);
  expect(written).toEqual([]);
  await vi.advanceTimersByTimeAsync(1);
  expect(written).toEqual([['/a', dock.layout()]]);
  dispose();
});

test('a change not written yet goes to the workspace it was made in when another opens', async () => {
  const { dock, written, setRoot, dispose } = setup({ '/a': layoutWith('Scope'), '/b': layoutWith('Performance') });
  setRoot('/a');
  await vi.advanceTimersByTimeAsync(0);
  dock.setHeight(280);
  const made = dock.layout();
  setRoot('/b');
  await vi.advanceTimersByTimeAsync(0);
  expect(written).toEqual([['/a', made]]);
  expect(dock.shows('Performance')).toBe(true);
  await vi.advanceTimersByTimeAsync(LAYOUT_WRITE_MS * 2);
  expect(written).toHaveLength(1);
  dispose();
});

test('nothing is written without a workspace, and a failed write goes to the report only', async () => {
  const { dock, host, written, report, setRoot, dispose } = setup();
  dock.show('Scope');
  await vi.advanceTimersByTimeAsync(LAYOUT_WRITE_MS * 2);
  expect(written).toEqual([]);
  host.writeLayout.mockRejectedValueOnce(new Error('disk full'));
  setRoot('/a');
  await vi.advanceTimersByTimeAsync(0);
  dock.show('Performance');
  await vi.advanceTimersByTimeAsync(LAYOUT_WRITE_MS);
  expect(report).toHaveBeenCalledWith('The layout could not be saved: disk full');
  dispose();
});
