// The native side's log in the Log panel: the host sends every record the Rust side logs (`log_sink.rs`; the target of a record names its source),
// and this feeds each one to the Log. Bound for the life of the shell, as the quit request is (workspace-quit.ts).
import type { AppLogHost, AppLogRecord } from '@digi/workbench-core/host/host.ts';
import { onCleanup, onMount } from 'solid-js';
import { LOG_SOURCES, type LogSource } from '@digi/workbench-core/log/log-entry.ts';
import type { LogWriter } from './log';

/** The Log source of a record's target; a target that is no source (a record of a library the app uses) is the app's own. */
export const appLogSource = (target: string): LogSource => LOG_SOURCES.find((source) => source === target) ?? 'app';

/** Listen to the host's records; resolves to the function that stops listening. */
export const listenAppLog = (host: AppLogHost, writer: Pick<LogWriter, 'logEvent'>): Promise<() => void> =>
  host.onRecord((record: AppLogRecord) =>
    writer.logEvent(appLogSource(record.source), record.level, record.text, record.detail),
  );

export function bindAppLog(options: {
  host: { logs?: AppLogHost };
  writer: Pick<LogWriter, 'logEvent'>;
  report(message: string): void;
}) {
  let active = true;
  let unlisten: (() => void) | undefined;
  onCleanup(() => {
    active = false;
    unlisten?.();
  });
  onMount(() => {
    const { logs } = options.host;
    if (!logs) return;
    void listenAppLog(logs, options.writer)
      .then((stop) => {
        if (active) unlisten = stop;
        else stop();
      })
      .catch((error: unknown) => {
        if (active) options.report(String(error));
      });
  });
}
