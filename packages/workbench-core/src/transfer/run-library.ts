import { jobReported } from '../jobs/jobs.ts';
import type { Note } from '../library/module-compiler.ts';
import { errorLine } from '../modules/backend.ts';
import type { TransferApp } from './app.ts';

/**
 * Run a local library operation (import, compile, remove) as a job of the `library` group: it never waits on or is refused by the target's job or a
 * device read, and it does not touch the target's slot or session. Its lines and its end go to the Log (a failure also stays on the page, as its banner), and the library is read again
 * at its end. A library job asked for while another one runs waits, in sight, and starts after it.
 */
export async function runLibrary(
  app: TransferApp,
  what: string,
  f: (note: Note) => Promise<string[] | void>,
): Promise<void> {
  const { libraryBusy, queueJob, setLibraryError, takeWaiting } = app.state;
  const behind = libraryBusy();
  if (behind) {
    queueJob({ group: 'library', what, behind, start: () => void runLibrary(app, what, f) });
    return;
  }
  try {
    await app.jobs.runJob(what, { group: 'library' }, async (job) => {
      setLibraryError(undefined);
      try {
        // what the work says as it goes (Adding x) is this job's detail, which the page shows, and its line in the Log
        const lines = await f((text) => job.progress(undefined, text));
        for (const text of lines ?? []) app.env.logJob({ group: 'library', level: 'info', text });
      } catch (e) {
        setLibraryError(errorLine(e));
        throw e;
      } finally {
        // the job says only that the library changed: the wanted device stays the one read
        await (app.libraryReader.state()
          ? app.libraryReader.invalidate()
          : app.libraryReader.read(app.state.libraryDevice()));
      }
    });
  } catch (e) {
    // the job wrote its failed line and the page its banner
    if (!jobReported(e)) throw e;
  } finally {
    takeWaiting('library')?.start();
  }
}
