// The page's words: the groups of the list, what a mapping is, the steps of LEARN and why something was not done.
import { queryErrorText, trackName, type QueryError, type QueryOutcome } from '@digi/module-ui';
import { Refusal, Stage, State, type LearnReply, type Mapping, type Record as SavedRecord, type WriteReply } from './gen/midi_mappings_pb.js';

// the record's fields hold two values each (dk_midi_mapping)
export const trackOf = (record: Pick<SavedRecord, 'target'> | undefined) => (record?.target ?? 0) & 0x1f;
export const channelOf = (record: Pick<SavedRecord, 'source'> | undefined) => (record?.source ?? 0) & 0xf;
export const kindOf = (record: Pick<SavedRecord, 'source'> | undefined) => (record?.source ?? 0) >> 4;
export const isAction = (record: Pick<SavedRecord, 'target'> | undefined) => (record?.target ?? 0) >> 5 === 3;

/** The number of the FX track that a reply names. A module older than the field says 0; its devices have the FX track at 16. */
export const fxTrackOf = (reply: { fxTrack: number }): number => reply.fxTrack || 16;

/** The kinds of a source (DK_MIDI_*). */
export const NRPN = 2;
export const NOTE = 3;

const NOTES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];

/** "CC 74", "NRPN 1:20" or "Note C5"; note 60 is C5, as on the instrument. */
export function controlText(source: number, number: number): string {
  const kind = source >> 4;
  if (kind === NRPN) return `NRPN ${number >> 7}:${number & 0x7f}`;
  if (kind === NOTE) return `Note ${NOTES[number % 12]}${Math.floor(number / 12)}`;
  return `CC ${number}`;
}

/**
 * Which mapping a slot holds: its knob and its source. A row lasts as long as this does, so its open form and its error do not move to a different mapping.
 * A new range is the same mapping.
 */
export const identityOf = (mapping: Pick<Mapping, 'slot' | 'record'>) => {
  const record = mapping.record;
  return [mapping.slot, record?.source, record?.number, record?.target, record?.code, record?.module, record?.item].join(' ');
};

/** The mappings by group, in the order of the device's screen: by track, FX after the tracks, the modules of actions, unusable records last. */
export function trackGroups(mappings: readonly Mapping[], fxTrack: number): { title: string; slots: number[] }[] {
  const order = (m: Mapping) => (m.state === State.UNUSABLE ? 0x2_0000_0000 : isAction(m.record) ? 0x1_0000_0000 + (m.record?.module ?? 0) : trackOf(m.record));
  const groups = new Map<number, { title: string; slots: number[] }>();
  for (const mapping of mappings.toSorted((a, b) => order(a) - order(b) || a.slot - b.slot)) {
    const key = order(mapping);
    const title = key >= 0x2_0000_0000 ? 'Unknown' : key >= 0x1_0000_0000 ? mapping.module || 'Not loaded' : trackName(key, fxTrack);
    const group = groups.get(key);
    if (group) group.slots.push(mapping.slot);
    else groups.set(key, { title, slots: [mapping.slot] });
  }
  return [...groups.values()];
}

export const sourceText = (record: SavedRecord | undefined) => `${controlText(record?.source ?? 0x10, record?.number ?? 0)}, channel ${channelOf(record) + 1}`;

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
  [Refusal.EXISTS]: 'This mapping exists already.',
  [Refusal.SOURCE]: 'This control cannot be mapped.',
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
  // an action has no track, and a key or a pad of the controller starts it
  const control = isAction(learn)
    ? `Step 2 of 2: send a note or CC. Action: ${knob}.`
    : `Step 2 of 2: move a control on your controller. Knob: ${knob}, ${trackName(learn.track, fxTrackOf(learn))}.`;
  const lines = [learn.stage === Stage.CONTROL ? control : 'Step 1 of 2: press a knob on the instrument.'];
  if (learn.refusal !== Refusal.NONE) lines.push(refusalText(learn.refusal));
  else if (learn.saved) lines.push(`${controlText(learn.source, learn.number)} saved for ${knob}.`);
  return lines;
}
