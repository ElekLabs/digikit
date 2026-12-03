// The section index of the Settings page: the sections, and which section is the current one for a scroll position.
export interface SectionLink {
  id: string;
  label: string;
}

export const sections: SectionLink[] = [
  { id: 'settings-appearance', label: 'Appearance' },
  { id: 'settings-startup', label: 'Startup' },
  { id: 'settings-new-workspaces', label: 'New workspaces' },
  { id: 'settings-layout', label: 'Layout' },
  { id: 'settings-shortcuts', label: 'Keyboard' },
  { id: 'settings-imported', label: 'Imported modules' },
  { id: 'settings-symbols', label: 'Symbols' },
];

export const sectionIds = sections.map((section) => section.id);

/**
 * The section being read: the last one whose top has reached `offset` below the top of the scroll area, or the first one.
 * `tops` are the distances of the sections' tops from the top of the area, in `ids` order.
 */
export function currentSection(ids: string[], tops: number[], offset: number): string | undefined {
  let current = ids[0];
  for (const [index, id] of ids.entries()) if (tops[index] <= offset) current = id;
  return current;
}
