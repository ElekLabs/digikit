// The steps that put a card on the emulator, shared by every command that starts one: mount it from the document, select the emulator,
// boot. Every start selects the emulator, as `bootCard` does today (Start, Revert, Locate, Use Current Firmware, the recovery restart). The boot's spec is read from the document by the executor, so Start and Reload see the same document.
import type { Step } from '../plan';

export const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

/** The boot step of the firmware at `path`; `why` is the status area's line when it has started; `cold`: without the checkpoint. */
export const bootStep = (path: string, why = 'Workspace started at', cold = false): Step => ({
  kind: 'boot',
  why,
  ...(cold && { cold: true as const }),
  text: `Loading ${fileName(path)}…`,
});

/** The step that loads the running card again from the document. */
export const rebootStep = (path: string, how: 'reload' | 'cold', why: string): Step => ({
  kind: 'reboot',
  how,
  why,
  text: `Loading ${fileName(path)}…`,
});

/** Mount the document's card (on the firmware `replacement`, when given), select the emulator and boot. */
export const startSteps = (path: string, replacement?: string, how: { why?: string; cold?: boolean } = {}): Step[] => [
  { kind: 'mount', ...(replacement !== undefined && { replacement }), text: 'Mounting card…' },
  { kind: 'selectTarget', target: { kind: 'emulator' } },
  bootStep(replacement ?? path, how.why, how.cold),
];
