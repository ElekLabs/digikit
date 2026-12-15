// The section index of the Settings page: the sections, and which section is the current one for a scroll position.
export interface SectionLink {
  id: string;
  label: string;
}

export const sections: SectionLink[] = [
  { id: 'settings-appearance', label: 'Appearance' },
  { id: 'settings-workspaces', label: 'Workspaces' },
  { id: 'settings-layout', label: 'Layout' },
  { id: 'settings-shortcuts', label: 'Keyboard' },
  { id: 'settings-imported', label: 'Imported modules' },
  { id: 'settings-symbols', label: 'Symbols' },
  { id: 'settings-performance', label: 'Performance' },
];

export const sectionIds = sections.map((section) => section.id);

/** A fraction of the viewport height: a section is the one being read once its heading has scrolled up to this line. */
export const READING_LINE = 0.25;

export interface ScrollState {
  /** The sections' tops in scroll-content coordinates, in section order. */
  tops: number[];
  scrollTop: number;
  viewportHeight: number;
  scrollHeight: number;
}

/**
 * The section being read: the last one whose heading has scrolled past the reading line, about a quarter down the viewport, or the first.
 * At the very bottom of the scroll the last section is the one, as short sections there never reach the line.
 */
export function activeSection(
  ids: string[],
  { tops, scrollTop, viewportHeight, scrollHeight }: ScrollState,
): string | undefined {
  if (scrollHeight > viewportHeight && scrollTop + viewportHeight >= scrollHeight - 1) return ids[ids.length - 1];
  const line = scrollTop + viewportHeight * READING_LINE;
  let current = ids[0];
  for (const [index, id] of ids.entries()) {
    const top = tops[index];
    if (top !== undefined && top <= line) current = id;
  }
  return current;
}
