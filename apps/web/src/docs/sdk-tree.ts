/** One page in the menu. */
export interface MenuPage {
  id: string;
  title: string;
}
/** A folder of pages: its own index page (when it has one), its pages and its subfolders (`gen/imports` is a group of `gen`). */
export interface MenuGroup {
  name: string;
  /** The folder's path, the tie-break of the ordering. */
  path: string;
  /** The order of the folder's index page; none without an index. */
  order?: number;
  index?: MenuPage;
  pages: MenuPage[];
  groups: MenuGroup[];
  /** Generated pages: listed after the hand-written pages and the subfolders. */
  generated: MenuPage[];
}
/** A purpose group of areas, with its plain name. */
export interface MenuSection {
  name: string;
  areas: MenuGroup[];
}

/** A page of the `sdkDocs` collection (src/content.config.ts): the part the menu reads; a collection entry fits. */
export interface Entry {
  id: string;
  data: {
    title: string;
    header?: string | undefined;
    area?: string | undefined;
    tier?: string | undefined;
    group?: string | undefined;
    generated?: boolean | undefined;
    hidden?: boolean | undefined;
    order: number;
    kind: 'index' | 'header' | 'overview';
  };
}

const byText = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
const byPage = (a: Entry, b: Entry) => a.data.order - b.data.order || byText(a.id, b.id);
/** Total order: folders with an index by its order, then those without by path; ties by path. */
const byGroup = (a: MenuGroup, b: MenuGroup) =>
  a.order === undefined && b.order === undefined
    ? byText(a.path, b.path)
    : a.order === undefined
      ? 1
      : b.order === undefined
        ? -1
        : a.order - b.order || byText(a.path, b.path);
const pageOf = (e: Entry): MenuPage => ({ id: e.id, title: e.data.title });

/**
 * The menu of the SDK pages from their front matter: the areas with no group, then the groups in the order of their first area; in each, areas, then
 * tiers, then pages, each level in `order` (then by path). Hidden pages are left out.
 */
export function sdkMenu(entries: readonly Entry[]): {
  overview?: MenuPage;
  areas: MenuGroup[];
  sections: MenuSection[];
} {
  const sorted = [...entries].toSorted(byPage);
  const areas = new Map<string, MenuGroup>();
  const group = (name: string, path: string): MenuGroup => ({ name, path, pages: [], groups: [], generated: [] });
  const sectionOf = new Map<string, string>();
  for (const e of sorted) {
    if (e.data.kind === 'overview' || !e.data.area || e.data.hidden) continue;
    if (e.data.group) sectionOf.set(e.data.area, e.data.group);
    const area = areas.get(e.data.area) ?? areas.set(e.data.area, group(e.data.area, e.data.area)).get(e.data.area)!;
    const tier = e.data.tier;
    const target = tier
      ? (area.groups.find((t) => t.path === `${area.path}/${tier}`) ??
        area.groups[area.groups.push(group(tier, `${area.path}/${tier}`)) - 1])
      : area;
    if (e.data.kind === 'index') {
      target.index = pageOf(e);
      target.name = e.data.title;
      target.order = e.data.order;
    } else (e.data.generated ? target.generated : target.pages).push(pageOf(e));
  }
  const overview = sorted.find((e) => e.data.kind === 'overview');
  const result = [...areas.values()].toSorted(byGroup);
  for (const a of result) a.groups.sort(byGroup);
  const sections: MenuSection[] = [];
  for (const area of result) {
    const name = sectionOf.get(area.path);
    if (name === undefined) continue;
    const section = sections.find((s) => s.name === name);
    if (section) section.areas.push(area);
    else sections.push({ name, areas: [area] });
  }
  return { overview: overview && pageOf(overview), areas: result.filter((a) => !sectionOf.has(a.path)), sections };
}
