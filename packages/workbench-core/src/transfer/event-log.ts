// A progress event of a Transfer job as a Log entry, on the running job: a refusal, a compile failure or a conflict is a warning with its reason (and what can
// be done about it), the other events are info lines. The page's banner and the Log drawer show these same entries. One event is one entry: a caller
// does not write it too.
import type { TransferEvent } from '../modules/dktransfer.ts';
import type { TransferApp } from './app.ts';
import type { TransferEntryData } from './entry-data.ts';
import { eventText, serviceRefusalRecovery, serviceRefusalText } from './transfer-core.ts';

/** `progress`: the progress line of the running job, which the job writes to the Log itself; an info event goes there instead. */
export function logTransferEvent(app: TransferApp, e: TransferEvent, progress?: (text: string) => void): void {
  if (e.event === 'refuse' && e.refusal) {
    const recovery = serviceRefusalRecovery([e.refusal], app.target.target().kind);
    const data: TransferEntryData = { kind: 'service-refusal', refusal: e.refusal, ...(recovery && { recovery }) };
    app.jobs.noteTo('target', serviceRefusalText(e.refusal), {
      level: 'warn',
      data,
      ...(recovery && { detail: recovery.hint }),
    });
  } else if (e.event === 'compile-failed' || e.event === 'conflict')
    app.jobs.noteTo('target', eventText(e), { level: 'warn' });
  else if (progress) progress(eventText(e));
  else app.jobs.noteTo('target', eventText(e));
}
