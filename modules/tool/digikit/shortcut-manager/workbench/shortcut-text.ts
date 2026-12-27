// The page's words: names of modules and keys, notes on an action, and why something was not done.
import type { QueryError } from '@digi/module-ui';
import { keyOf } from './actions';
import { Refusal, type Action, type Key } from './gen/shortcuts_pb.js';

/** `digikit/track-manager` reads as `Track manager`. */
export function moduleName(id: string): string {
  const name = id.slice(id.indexOf('/') + 1).replaceAll(/[-_]/g, ' ');
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** Names the action that has the keys; its module too, unless the two have one name. */
export function clashText(label: string, moduleId: string): string {
  const module = moduleName(moduleId);
  return `${label === module ? label : `${label} (${module})`} has these keys.`;
}

/** The keys as the user presses them, such as `FUNC + PLAY`. */
export function keysText(keys: readonly Key[], action: Pick<Action, 'hold' | 'press' | 'pressCount'>): string {
  if (!action.press) return 'No keys';
  const name = (first: number, count: number) => keyOf(keys, first, count)?.name ?? 'Unknown key';
  const press = name(action.press, action.pressCount);
  return action.hold ? `${name(action.hold, 1)} + ${press}` : press;
}

/** What the user must know about the keys of an action, one sentence each. */
export function actionNotes(action: Action): string[] {
  const notes: string[] = [];
  if (action.clash) notes.push('A different action has these keys, so they do not operate this one.');
  if (action.noRoom) notes.push('There is no room for these keys, so they do nothing.');
  if (action.inactive) notes.push('This instrument does not have one of these keys.');
  if (action.stockName) notes.push(`Also used by: ${action.stockName}`);
  if (action.pageOnly) notes.push('Operates only on its page.');
  return notes;
}

const refusals: Record<Refusal, string> = {
  [Refusal.NONE]: '',
  [Refusal.NO_PROJECT]: 'No project.',
  [Refusal.NO_ROOM]: 'No room.',
  [Refusal.MODULE_GONE]: 'Module gone.',
  [Refusal.UPDATE_DIGIKIT]: 'Update digikit.',
  [Refusal.SHORTCUTS_FULL]: 'Shortcuts full.',
  [Refusal.CARD_ERROR]: 'Card error.',
  [Refusal.TRY_AGAIN]: 'Try again.',
  [Refusal.NOT_IN_THIS_PROJECT]: 'Saved, not in this project.',
  [Refusal.USED_BY_OTHER_KEYS]: 'Used by other keys.',
};

/** The words of a change that the device did not make. A change that only missed the current project was saved. */
export function refusalText(refusal: Refusal): string {
  // a newer device can send a value that this page does not know
  const words = (refusals as Partial<typeof refusals>)[refusal] ?? 'Try again.';
  if (refusal === Refusal.NONE || refusal === Refusal.NOT_IN_THIS_PROJECT) return words;
  return `Not saved: ${words.charAt(0).toLowerCase()}${words.slice(1)}`;
}

export const SAVE_PROJECT_TEXT = 'Save the project to keep it.';

/** A failed request in a short sentence. */
export function queryErrorText(error: QueryError): string {
  switch (error.kind) {
    case 'busy':
      return 'The instrument is busy. Try again in a moment.';
    case 'timeout':
      return 'The instrument did not answer.';
    case 'unavailable':
      return 'The instrument is not reachable.';
    case 'refused':
      return 'The instrument did not accept that.';
    case 'unknown-method':
      return 'The shortcut manager on the instrument is another version than this page. Install it again.';
    case 'too-big':
    case 'format':
      return 'The instrument sent a reply that the page could not read.';
  }
}
