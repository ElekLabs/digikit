// The page's words: the groups of the list, what a mapping is, the steps of LEARN and why something was not done.
import { queryErrorText, type QueryError, type QueryOutcome } from '@digi/module-ui';
import { Refusal, Stage, State, type LearnReply, type Mapping, type Record as SavedRecord, type WriteReply } from './gen/midi_mappings_pb.js';

const FX_TRACK = 16;

export const trackName = (track: number) => (track === FX_TRACK ? 'FX' : `Track ${track + 1}`);

// the record's fields hold two values each (dk_midi_mapping)
export const trackOf = (record: Pick<SavedRecord, 'target'> | undefined) => (record?.target ?? 0) & 0x1f;
export const channelOf = (record: Pick<SavedRecord, 'source'> | undefined) => (record?.source ?? 0) & 0xf;

/**
 * Which mapping a slot holds: its knob and its source. A row lasts as long as this does, so its open form and its error do not move to a different mapping.
 * A new range is the same mapping.
 */
export const identityOf = (mapping: Pick<Mapping, 'slot' | 'record'>) => {
  const record = mapping.record;
  return [mapping.slot, record?.source, record?.number, record?.target, record?.code, record?.module, record?.item].join(' ');
};

/** The mappings by group, in the order of the device's screen: by track, FX after the tracks, unusable records last. */
export function trackGroups(mappings: readonly Mapping[]): { title: string; slots: number[] }[] {
  const order = (m: Mapping) => (m.state === State.UNUSABLE ? FX_TRACK + 1 : trackOf(m.record));
  const groups = new Map<number, number[]>();
  for (const mapping of mappings.toSorted((a, b) => order(a) - order(b) || a.slot - b.slot)) {
    const slots = groups.get(order(mapping));
    if (slots) slots.push(mapping.slot);
    else groups.set(order(mapping), [mapping.slot]);
  }
  return [...groups].map(([group, slots]) => ({ title: group > FX_TRACK ? 'Unknown' : trackName(group), slots }));
}

export const sourceText = (record: SavedRecord | undefined) => `CC ${record?.number ?? 0}, channel ${channelOf(record) + 1}`;

const states: Record<State, string> = {
  [State.WORKS]: '',
  [State.MODULE_NOT_LOADED]: 'Module not loaded',
  [State.OTHER_MACHINE]: 'Other machine on the track',
  [State.UNUSABLE]: 'This version cannot use this mapping. You can delete it.',
};

/** What the user must know about a mapping; empty when it works. */
export const stateText = (state: State): string => (states as Partial<typeof states>)[state] ?? '';

const refusals: Record<Refusal, string> = {
  [Refusal.NONE]: '',
  [Refusal.NO_PAGE]: 'Open a parameter page on the instrument.',
  [Refusal.TRACK]: 'This track cannot be mapped.',
  [Refusal.NO_PARAMETER]: 'This knob has no parameter.',
  [Refusal.UNMAPPABLE]: 'This knob cannot be mapped.',
  [Refusal.LIST_FULL]: 'The list is full. Delete a mapping.',
  [Refusal.NO_PROJECT]: 'No project',
  [Refusal.BUSY]: 'The instrument is busy. Try again in a moment.',
  [Refusal.UPDATE_DIGIKIT]: 'Update digikit on the instrument.',
  [Refusal.NOT_SAVED]: 'Not saved',
  [Refusal.CHANGED]: 'The mapping changed. Cancel, then edit again.',
  [Refusal.EXISTS]: 'This control already sets this knob.',
};

// a newer device can send a value that this page does not know
export const refusalText = (refusal: Refusal): string => (refusals as Partial<typeof refusals>)[refusal] ?? 'Not saved';

export const errorText = (error: QueryError) => queryErrorText(error, 'MIDI mappings module');

/** What went wrong with a request that changes something; empty when it was done. */
export function writeFailure(out: QueryOutcome<WriteReply>): string {
  return out.ok ? refusalText(out.value.refusal) : errorText(out.error);
}

/** The same for a delete, where "nothing was saved" would be the wrong words. */
export function deleteFailure(out: QueryOutcome<WriteReply>): string {
  if (out.ok && out.value.refusal === Refusal.CHANGED) return 'Not deleted. The mapping changed.';
  if (out.ok && out.value.refusal === Refusal.NOT_SAVED) return 'Not deleted';
  return writeFailure(out);
}

/** The step of LEARN and the result of the last press or control, one sentence each; none while it is off. */
export function learnText(learn: LearnReply): string[] {
  if (learn.stage === Stage.OFF) return [];
  const knob = learn.name;
  const lines =
    learn.stage === Stage.CONTROL
      ? [`Step 2 of 2: move a control on your controller. Knob: ${knob}, ${trackName(learn.track)}.`]
      : ['Step 1 of 2: press a knob on the instrument.'];
  if (learn.refusal !== Refusal.NONE) lines.push(refusalText(learn.refusal));
  else if (learn.saved) lines.push(`CC ${learn.number} saved for ${knob}.`);
  return lines;
}
