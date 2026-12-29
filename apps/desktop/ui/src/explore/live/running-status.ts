// The live measurement in words: each state of it, and what the last window can and cannot say.
import type { LiveRunState } from '@digi/workbench-core/live/live-run.ts';

export interface RunningStatus {
  text: string;
  failed: boolean;
  /** A sentence after the text, with what more there is to say of it for who asks. */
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
      return say('Starting the measurement…');
    case 'stopping':
      return say('Stopping the measurement…');
    case 'failed':
      return state.refused ? say(state.reason) : say(`The measurement failed: ${state.reason}`, true);
    case 'measuring':
      break;
  }
  const { window, notes } = state;
  if (state.release === undefined)
    return say('The image that runs is not a known release: its code cannot be placed.', true);
  if (state.release !== release) return say('The target runs another release than the one shown here.');
  if (!window) return say('Measuring…');
  const { functions, modules, unidentified, measures } = window;
  const ran = functions.length
    ? `${some(functions.length, 'function')} of the main processor ran in the last second.`
    : 'Nothing of the firmware ran in the last second.';
  const ours = modules.length ? `Also ${some(modules.length, 'function of digikit', 'functions of digikit')}.` : '';
  const unnamed = unidentified.addresses
    ? {
        text: 'Some code has no name yet.',
        detail: `${some(unidentified.addresses, 'instruction')} ran that no function of the database and no symbol of ours holds.`,
      }
    : undefined;
  const said = say(
    [
      ran,
      // the list and the map hold more than the last second: said, so that the numbers do not look wrong
      functions.length ? 'What ran in the 3 seconds before is still shown.' : '',
      ours,
      measures.ran ? '' : 'Only samples: what is not lit may have run.',
      'Only the main processor is measured.',
      ...notes,
    ]
      .filter(Boolean)
      .join(' '),
  );
  return { ...said, more: unnamed };
}
