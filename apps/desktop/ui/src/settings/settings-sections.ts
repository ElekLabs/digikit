// The section index of the Settings page: groups and their sections, and which section is the current one for a scroll position.
export interface SectionLink {
  id: string;
  label: string;
}

export interface SectionGroup {
  label: string;
  /** The group's own section, when it has no sub-sections of its own (Keyboard, Symbols). */
  id?: string;
  items: SectionLink[];
}

export const sectionGroups: SectionGroup[] = [
  {
    label: 'General',
    items: [
      { id: 'settings-appearance', label: 'Appearance' },
      { id: 'settings-startup', label: 'Startup' },
    ],
  },
  {
    label: 'Workspaces',
    items: [
      { id: 'settings-new-workspaces', label: 'New workspaces' },
      { id: 'settings-layout', label: 'Layout' },
    ],
  },
  { label: 'Keyboard', id: 'settings-shortcuts', items: [] },
  { label: 'Modules', items: [{ id: 'settings-imported', label: 'Imported modules' }] },
  { label: 'Symbols', id: 'settings-symbols', items: [] },
];

export const sectionIds = sectionGroups.flatMap((group) => (group.id ? [group.id] : group.items.map((i) => i.id)));

/**
 * The section being read: the last one whose top has reached `offset` below the top of the scroll area, or the first one.
 * `tops` are the distances of the sections' tops from the top of the area, in `ids` order.
 */
export function currentSection(ids: string[], tops: number[], offset: number): string | undefined {
  let current = ids[0];
  for (const [index, id] of ids.entries()) if (tops[index] <= offset) current = id;
  return current;
}
