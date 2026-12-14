// The native log in the Log panel: the host's records, by their target, become Log entries (apps/desktop/ui/src/log/app-log.ts).
import { expect, test } from 'vitest';
import type { AppLogRecord } from '@digi/workbench-core/host/host.ts';
import { listenAppLog } from '../../src/log/app-log';
import type { LogSource } from '@digi/workbench-core/log/log-entry.ts';

test('a record becomes an entry of the source its target names, an unknown target the app', async () => {
  let send!: (record: AppLogRecord) => void;
  let stopped = false;
  const host = {
    onRecord: async (receive: (record: AppLogRecord) => void) => {
      send = receive;
      return () => void (stopped = true);
    },
  };
  const got: unknown[] = [];
  const stop = await listenAppLog(host, { logEvent: (...args) => void got.push(args) });
  send({ source: 'workspace', level: 'warn', text: 'the card boots cold', detail: 'why' });
  send({ source: 'emulator', level: 'error', text: 'emulator startup failed' });
  send({ source: 'wry::webview', level: 'debug', text: 'created' });
  const entry = (source: LogSource, level: string, text: string, detail?: string) => [source, level, text, detail];
  expect(got).toEqual([
    entry('workspace', 'warn', 'the card boots cold', 'why'),
    entry('emulator', 'error', 'emulator startup failed'),
    entry('app', 'debug', 'created'),
  ]);
  stop();
  expect(stopped).toBe(true);
});
