import { createSignal } from 'solid-js';
import { describe, expect, test } from 'vitest';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createLayout } from '../src/layout.ts';
import { createLog, createLogView } from '../src/log.ts';
import { filterEntries, jobEntry } from '../src/log-core.ts';

/** A log on the dock the app gives it: the Log is showing when a pane has it, and an error that needs attention shows it. */
const workbench = (storage = memoryKeyValue()) => {
  const dock = createLayout(storage);
  return {
    dock,
    ...createLog(
      storage,
      createLogView(dock, () => true),
    ),
  };
};

describe('Workbench log', () => {
  test('while the dock is not on screen an error stays unread, the Log is not marked seen and nothing opens', () => {
    const dock = createLayout(memoryKeyValue());
    const [visible, setVisible] = createSignal(false);
    const { log, logWriter } = createLog(memoryKeyValue(), createLogView(dock, visible));
    dock.show('Log');
    logWriter.logEvent('transfer', 'error', 'Upload failed');
    expect(log.unread()).toBe(1);
    dock.hide('Log');
    logWriter.logEvent('transfer', 'error', 'Upload failed again');
    expect(log.unread()).toBe(2);
    expect(dock.shows('Log')).toBe(false);
    setVisible(true);
    logWriter.logInput({ source: 'build', level: 'error', text: 'Build failed' });
    expect(dock.shows('Log')).toBe(true);
    expect(log.unread()).toBe(0);
  });

  test('a finished or failed Transfer run (Add of a package) is an entry of the Transfer source and an error counts as unread', () => {
    const { dock, log, logWriter } = workbench();
    const line = { group: 'target', level: 'info', text: 'Adding: done in 0.1 s' } as const;
    logWriter.logInput(jobEntry(line));
    expect(filterEntries(log.entries(), { source: 'transfer', level: 'info' })).toHaveLength(1);
    expect(dock.open()).toBe(false);
    logWriter.logInput(
      jobEntry({
        group: 'target',
        level: 'error',
        text: 'Adding: failed: The module compiler did not answer within 10 s',
      }),
    );
    expect(log.entries()).toHaveLength(2);
    expect(log.unread()).toBe(1);
  });

  test('ordinary errors are unread and leave the dock closed', () => {
    const { dock, log, logWriter } = workbench();

    logWriter.logEvent('card', 'info', 'Card attached');
    logWriter.logEvent('card', 'error', 'Sync failed');

    expect(dock.open()).toBe(false);
    expect(log.unread()).toBe(1);
  });

  test('errors are seen once the Log shows, and what arrives while it shows is seen', () => {
    const { dock, log, logWriter } = workbench();
    logWriter.logEvent('transfer', 'error', 'Upload failed');

    dock.show('Log');
    log.markSeen();
    expect(log.unread()).toBe(0);
    logWriter.logEvent('transfer', 'error', 'Retry failed');
    expect(log.unread()).toBe(0);
    dock.hide('Log');

    logWriter.logEvent('transfer', 'error', 'Another upload failed');
    expect(log.unread()).toBe(1);
  });

  test('a qualifying single entry or batch shows the Log in a pane, in place of another instrument', () => {
    const { dock, log, logWriter } = workbench();
    dock.show('Scope');

    logWriter.logInput({ source: 'build', level: 'error', text: 'Build failed' });
    expect(dock.shows('Log')).toBe(true);
    expect(dock.panes()).toEqual(['Log']);
    expect(log.unread()).toBe(0);

    dock.show('Performance');
    expect(dock.shows('Log')).toBe(false);
    logWriter.logInputs([
      { source: 'device', level: 'error', text: 'A runtime warning', rt: { origin: 'device', module: '' } },
    ]);
    expect(dock.shows('Log')).toBe(false);
    expect(log.unread()).toBe(1);

    logWriter.logInputs([
      { source: 'device', level: 'info', text: 'Started', rt: { origin: 'device', module: '' } },
      { source: 'device', level: 'error', text: 'fault: stopped', rt: { origin: 'device', module: '' } },
    ]);
    expect(dock.shows('Log')).toBe(true);
    expect(log.unread()).toBe(0);
  });

  test('with two panes the Log takes the second and leaves the first', () => {
    const { dock, logWriter } = workbench();
    dock.show('Scope');
    dock.split();
    dock.setPane(1, 'Performance');

    logWriter.logInput({ source: 'build', level: 'error', text: 'Build failed' });

    expect(dock.panes()).toEqual(['Scope', 'Log']);
  });

  test('workbenches keep separate log, dock, and Follow state', () => {
    const firstStorage = memoryKeyValue({ 'digikit.logFollow': 'off' });
    const secondStorage = memoryKeyValue();
    const first = workbench(firstStorage);
    const second = workbench(secondStorage);

    expect(first.log.followOn()).toBe(false);
    expect(second.log.followOn()).toBe(true);
    first.log.setFollowOn(true);
    second.log.setFollowOn(false);
    expect(first.log.followOn()).toBe(true);
    expect(second.log.followOn()).toBe(false);
    expect(firstStorage.get('digikit.logFollow')).toBe('on');
    expect(secondStorage.get('digikit.logFollow')).toBe('off');

    first.logWriter.logEvent('card', 'error', 'First window error');
    second.dock.show('Scope');
    expect(first.dock.open()).toBe(false);
    expect(first.log.unread()).toBe(1);
    expect(second.log.unread()).toBe(0);
    expect(second.log.entries()).toEqual([]);
    second.logWriter.logEvent('build', 'error', 'Second window error');
    expect(second.dock.shows('Log')).toBe(true);
    expect(second.log.entries().map((entry) => entry.text)).toEqual(['Second window error']);
    expect(first.dock.open()).toBe(false);
    expect(first.log.unread()).toBe(1);
    expect(first.log.entries().map((entry) => entry.text)).toEqual(['First window error']);
  });
});
