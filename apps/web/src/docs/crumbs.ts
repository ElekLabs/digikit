/** A menu entry of Starlight's route data: the part the breadcrumb reads. */
export type CrumbEntry = { type: 'link'; isCurrent: boolean } | { type: 'group'; label: string; entries: CrumbEntry[] };

/** The labels of the menu groups that lead to the current page; undefined when the menu does not hold it. */
export function crumbs(entries: readonly CrumbEntry[]): string[] | undefined {
  for (const entry of entries) {
    if (entry.type === 'link') {
      if (entry.isCurrent) return [];
      continue;
    }
    const below = crumbs(entry.entries);
    if (below) return [entry.label, ...below];
  }
  return undefined;
}
