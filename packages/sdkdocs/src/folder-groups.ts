/** The menu groups of the SDK's areas, in menu order. The design system (`dk/ui`) stands above them, with no group. */
const groups: [name: string, areas: string[]][] = [
  ['Sound and machines', ['machines', 'fx', 'sample', 'host', 'dsp_link']],
  ['Sequencer and project', ['sequencer', 'project']],
  ['Screen and input', ['page', 'input', 'chooser', 'settings']],
  ['Files, card and USB', ['sdhc_large', 'usb_bulk']],
  ['Runtime', ['core', 'platform', 'runtime', 'shared']],
];

/** The group of an area that the table does not have. */
const OTHER = 'Other';

/** The group of a folder's area; none for the design system and for headers directly in `dk/`. */
export function groupOfFolder(folder: string): string | undefined {
  const area = folder.split('/')[1];
  if (area === undefined || area === 'ui') return undefined;
  return groups.find(([, areas]) => areas.includes(area))?.[0] ?? OTHER;
}

/** A group's place in the menu: no group first, `Other` last. */
export function groupRank(group: string | undefined): number {
  if (group === undefined) return -1;
  const i = groups.findIndex(([name]) => name === group);
  return i < 0 ? groups.length : i;
}

/**
 * The folder whose menu entry and overview show the pages of `folder`: a `gen` folder's pages stand with the hand-written pages of the folder
 * above it, and the glyph type (`dk/design`) is part of the design system.
 */
export function shownFolder(folder: string): string {
  if (folder === 'dk/design') return 'dk/ui';
  const parts = folder.split('/');
  const gen = parts.indexOf('gen');
  return gen < 0 ? folder : parts.slice(0, gen).join('/');
}
