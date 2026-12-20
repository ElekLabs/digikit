/** A story as the catalogue needs it: where it belongs (derived by the server, cli/components.mjs) and whether it is its component's showcase (the renderer's manifest). */
export interface Placed {
  name: string;
  section: string;
  component: string;
  showcase?: boolean;
  contract?: string | null;
}

/** A component's stories: the ones shown first (its showcase, or all of them when it has none) and the edge cases folded under them. */
export interface Group<T> {
  component: string;
  first: T[];
  edge: T[];
}
export interface Section<T> {
  id: string;
  groups: Group<T>[];
}

/**
 * The stories as sections in the given order (every section is there, empty or not; a section no one listed follows), each with its components in the order of their first story.
 * In a component that has a showcase story the showcase comes first and every other story is an edge case, the contract story first among them (the others keep their order); a
 * component without a showcase (the text specimens) lists its stories as they come.
 */
export function catalogue<T extends Placed>(stories: T[], order: string[]): Section<T>[] {
  const ids = [...order, ...new Set(stories.map((s) => s.section).filter((id) => !order.includes(id)))];
  return ids.map((id) => {
    const members = new Map<string, T[]>();
    for (const s of stories.filter((x) => x.section === id))
      members.set(s.component, [...(members.get(s.component) ?? []), s]);
    const groups = [...members].map(([component, list]): Group<T> => {
      const showcase = list.filter((s) => s.showcase);
      if (showcase.length === 0) return { component, first: list, edge: [] };
      const rest = list.filter((s) => !s.showcase);
      return {
        component,
        first: showcase,
        edge: [...rest.filter((s) => s.contract), ...rest.filter((s) => !s.contract)],
      };
    });
    return { id, groups };
  });
}
