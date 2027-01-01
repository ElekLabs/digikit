// The script in the editor, and the results that arrive for a document that is gone.
import { describe, expect, it } from 'vitest';
import { ScriptDraft } from '../workbench/script-editor/script-draft';

const draftOf = (name: string, text: string) => {
  const draft = new ScriptDraft('start');
  draft.rename(name);
  draft.edit(text);
  return draft;
};
const saved = (text: string) => ({ text, behind: undefined });

describe('a save that ends', () => {
  it('marks the text that was saved, although the editor is further by then', () => {
    const draft = draftOf('Mine', 'one');
    const ticket = draft.ticket();
    draft.edit('two');
    draft.saved(ticket, { name: 'Mine', played: true });
    expect([draft.name(), draft.changed(), draft.justSaved()]).toEqual(['Mine', true, false]);
    draft.edit('one');
    expect([draft.changed(), draft.justSaved()]).toEqual([false, true]);
  });

  it('belongs to the saved script but is not saved while the device does not have it', () => {
    const draft = new ScriptDraft('start');
    draft.edit('one');
    draft.rename('Mine');
    draft.saved(draft.ticket(), { name: 'Mine', played: false });
    expect([draft.isOf('Mine'), draft.changed(), draft.justSaved()]).toEqual([true, true, false]);
  });

  it.each([
    ['an example', (draft: ScriptDraft) => draft.startFrom('example')],
    ['an opened script', (draft: ScriptDraft) => draft.opened(draft.opening(), 'Other', saved('other'))],
    ['a new name', (draft: ScriptDraft) => draft.rename('Next')],
  ])('changes nothing after %s', (_, replace) => {
    const draft = draftOf('Mine', 'one');
    const ticket = draft.ticket();
    replace(draft);
    const before = [draft.name(), draft.text(), draft.changed()];
    draft.saved(ticket, { name: 'Mine', played: true });
    expect([draft.name(), draft.text(), draft.changed()]).toEqual(before);
    expect([draft.justSaved(), draft.isOf('Mine')]).toEqual([false, false]);
  });
});

describe('an opened script', () => {
  it('does not replace text that was typed while it was read', () => {
    const draft = draftOf('', 'mine');
    const ticket = draft.opening();
    draft.edit('mine, and more');
    expect(draft.opened(ticket, 'Other', saved('other'))).toBe('edited');
    expect(draft.text()).toBe('mine, and more');
  });

  it('is late after an example or a newer open', () => {
    const draft = draftOf('', 'mine');
    const first = draft.opening();
    const second = draft.opening();
    expect(draft.opened(first, 'First', saved('first'))).toBe('late');
    draft.startFrom('example');
    expect(draft.opened(second, 'Second', saved('second'))).toBe('late');
    expect(draft.text()).toBe('example');
  });

  it('is not saved while the device plays another version, until it is saved', () => {
    const draft = draftOf('', 'mine');
    draft.opened(draft.opening(), 'Other', { text: 'other', behind: 'older' });
    expect([draft.changed(), draft.behind(), draft.isOf('Other')]).toEqual([true, 'older', true]);
    draft.saved(draft.ticket(), { name: 'Other', played: true });
    expect([draft.changed(), draft.behind()]).toEqual([false, undefined]);
  });
});

it('counts the text of a deleted script as not saved', () => {
  const draft = draftOf('', 'mine');
  draft.opened(draft.opening(), 'Other', saved('other'));
  draft.deleted('Third');
  expect(draft.changed()).toBe(false);
  draft.deleted('Other');
  expect([draft.changed(), draft.isOf('Other')]).toEqual([true, false]);
});
