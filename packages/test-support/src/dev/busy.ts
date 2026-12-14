import { RpcError } from '@digi/control-client';
import { BackstopError, supervisor, type Supervisor } from '@digi/control-client';

/** The daemon's control error for a request that cannot run while a job is running (`BUSY`, docs/CONTROL.md). */
export const BUSY_CODE = 3;

export const isBusy = (error: unknown): boolean => error instanceof RpcError && error.code === BUSY_CODE;

export interface BusyOptions {
  onWait?: () => void;
  /** What the message names when the supervisor's backstop passes (the run directory of the daemon). */
  daemon?: string;
  supervisor?: Supervisor;
}

/**
 * BUSY is a refusal before any mutation: wait for the running job to finish and try again, never cancelling it. The wait is the supervisor's `held` wait,
 * so only its backstop ends it; the call then fails and the job is left running.
 */
export async function retryBusy<T>(operation: () => Promise<T>, options: BusyOptions = {}): Promise<T> {
  const { onWait, daemon, supervisor: owner = supervisor } = options;
  let waiting = false;
  try {
    const done = await owner.waitFor('held', `the daemon${daemon ? ` in ${daemon}` : ''} is busy`, async () => {
      try {
        return { value: await operation() };
      } catch (error) {
        if (!isBusy(error)) throw error;
        if (!waiting) onWait?.();
        waiting = true;
        return null;
      }
    });
    return done.value;
  } catch (error) {
    if (error instanceof BackstopError)
      throw new Error(
        `the daemon${daemon ? ` in ${daemon}` : ''} is still busy after ${error.ms} ms; its running job was left intact`,
        {
          cause: error,
        },
      );
    throw error;
  }
}
