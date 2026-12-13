import { DkSession, EmuUsbTransport, steppedClock } from '@digi/dk-session';
import { cancelJob, PROGRESS_HANG_S } from '@digi/test-support';
import { type PatchedSession } from '../test-runtime.ts';

/**
 * Read protocol state while paused using the existing USB transport's legacy 400,000-instruction poll step.
 * No wall time guards a call: an operation of any emulated length (a closure reload with logging raised steps for minutes) ends when it ends,
 * and a daemon that stops answering is closed by the session's watchdog, which fails the pending call.
 */
export async function withPausedFxProtocol<T>(
  runtime: Pick<PatchedSession, 'session'>,
  operation: (dk: DkSession) => Promise<T>,
): Promise<T> {
  const status = await runtime.session.status();
  if (status.mode !== 'paused') throw new Error('route protocol reads require a paused runtime');
  let active = true;
  // The daemon is paused: its emulated clock moves only by the transport's steps.
  const guarded = async <R>(method: string, params?: Record<string, unknown>) => {
    if (!active) throw new Error('route protocol is no longer active');
    const result = await runtime.session.client.call<R>(method, params);
    if (!active) throw new Error('route protocol is no longer active');
    return result;
  };
  const dk = new DkSession(new EmuUsbTransport(guarded, { stepInstructions: 400_000 }), {
    clock: steppedClock(
      () => runtime.session.watchStatus(),
      (instructions) => guarded('step', { instructions }),
      { hangMs: PROGRESS_HANG_S * 1000, cancel: cancelJob(runtime.session.client) },
    ),
  });
  try {
    return await operation(dk);
  } finally {
    active = false;
    dk.cancelPending();
  }
}
