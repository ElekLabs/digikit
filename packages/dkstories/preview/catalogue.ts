/** A story as the catalogue needs it: where it belongs (derived by the server, cli/components.mjs). */
export interface Placed {
  name: string;
  section: string;
  component: string;
}

export interface Group<T> {
  component: string;
  stories: T[];
}
export interface Section<T> {
  id: string;
  groups: Group<T>[];
}

/**
 * The stories as sections in the given order (every section is there, empty or not; a section no one listed follows), each with its components
 * in the order of their first story, and in a component the contract story first (the others keep their order).
 */
export function catalogue<T extends Placed>(stories: T[], order: string[]): Section<T>[] {
  const ids = [...order, ...new Set(stories.map((s) => s.section).filter((id) => !order.includes(id)))];
  return ids.map((id) => {
    const groups: Group<T>[] = [];
    for (const s of stories.filter((x) => x.section === id)) {
      let g = groups.find((x) => x.component === s.component);
      if (!g) groups.push((g = { component: s.component, stories: [] }));
      g.stories.push(s);
    }
    for (const g of groups) {
      const contract = (s: T) => (s.name.endsWith('-contract') ? 0 : 1);
      g.stories = g.stories
        .map((s, i) => ({ s, i }))
        .sort((a, b) => contract(a.s) - contract(b.s) || a.i - b.i)
        .map((x) => x.s);
    }
    return { id, groups };
  });
}
