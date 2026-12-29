// The live measurement in words: each state of it, and what the last window can and cannot say.
import type { LiveRunState } from '@digi/workbench-core/live/live-run.ts';

export interface RunningStatus {
  text: string;
  failed: boolean;
  /** A note after the text, with what more there is to say of it for who asks. */
  more?: { text: string; detail: string };
}

const some = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;

/** Nothing to say while nothing is measured and nothing ended. `release` is the one that is shown. */
export function runningStatus(state: LiveRunState, release: string | undefined): RunningStatus | undefined {
  const say = (text: string, failed = false) => ({ text, failed });
  switch (state.name) {
    case 'idle':
      return state.ended === undefined ? undefined : say(state.ended);
    case 'starting':
      return say('Starting measurement…');
    case 'stopping':
      return say('Stopping measurement…');
    case 'failed':
      return state.refused ? say(state.reason) : say(`Measurement failed: ${state.reason}`, true);
    case 'measuring':
      break;
  }
  const { window, notes } = state;
  if (state.release === undefined) return say('Unknown firmware on target', true);
  if (state.release !== release) return say('Target runs another release');
  if (!window) return say('Measuring…');
  const { functions, modules, unidentified, measures } = window;
  // the list and the map also hold the 3 seconds before: said, so that the numbers do not look wrong
  const shown = functions.length ? ' (shown: last 4 s)' : '';
  const unnamed = unidentified.addresses
    ? {
        text: 'Some code unnamed',
        detail: `${some(unidentified.addresses, 'address', 'addresses')} not in the database or digikit symbols`,
      }
    : undefined;
  const said = say(
    [
      `${some(functions.length, 'function')} · last 1 s${shown}`,
      modules.length ? some(modules.length, 'digikit function') : '',
      measures.ran ? '' : 'Samples only',
      'Main processor only',
      ...notes,
    ]
      .filter(Boolean)
      .join(' · '),
  );
  return { ...said, more: unnamed };
}
