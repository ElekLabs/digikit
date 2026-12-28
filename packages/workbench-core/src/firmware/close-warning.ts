// What closing the app comes to in each phase of a flash: the flash jobs' own answer to close-guard.ts.
import type { CloseWarning } from '../jobs/jobs-core.ts';
import type { FlashState } from './firmware-core.ts';

export interface FlashRun {
  /** The flash goes into the emulator, which stops with the app. */
  emulator: boolean;
  /** A system package and modules are installed after the flash. */
  setup: boolean;
}

/** The image can still be taken back: nothing is committed (the menu route commits with its last message). */
const sending = (s: FlashState): boolean =>
  s.phase === 'idle' || (s.phase === 'sending' && !s.flashing && (s.unit === 'bytes' || s.sent < s.total));

function installingWarning({ emulator }: FlashRun): CloseWarning {
  return {
    message: emulator
      ? 'The system package and modules are being installed in the emulator. Quit anyway? The installation stops.'
      : 'The system package and modules are being installed. Quit anyway? The installation stops; install them later from Transfer → Modules.',
    stay: 'Keep Installing',
  };
}

function writingWarning({ emulator, setup }: FlashRun): CloseWarning {
  const after = setup
    ? 'The system package and modules are then not installed; install them later from Transfer → Modules.'
    : 'The result is then not checked.';
  return {
    message: emulator
      ? 'The emulator is writing the firmware. Quit anyway? It stops with the app, so the flash does not finish.'
      : `The device has the firmware and writes it and restarts by itself. Quit anyway? ${after}`,
    stay: 'Keep Waiting',
  };
}

export function flashCloseWarning(state: FlashState, run: FlashRun): CloseWarning | undefined {
  if (state.phase === 'stopped' || state.phase === 'failed') return undefined;
  if (sending(state))
    return {
      message: `Firmware is being sent. Quit anyway? The ${run.emulator ? 'emulator' : 'device'} keeps its present firmware.`,
      stay: 'Keep Sending',
      stop: true,
    };
  if (state.phase === 'done') return run.setup ? installingWarning(run) : undefined;
  if (state.phase === 'rebooting' && state.stage === 'asking' && state.setup) return installingWarning(run);
  return writingWarning(run);
}
