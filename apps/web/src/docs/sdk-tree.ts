import type { CollectionEntry } from 'astro:content';

/** One page in the menu. */
export interface MenuPage {
  id: string;
  title: string;
}
/** A folder of pages: its own index page (when it has one) and its pages. */
export interface MenuGroup {
  name: string;
  /** The order of the group's index page (folders in path order). */
  order: number;
  index?: MenuPage;
  pages: MenuPage[];
}
/** An area (`platform`) with the pages directly in it and its tiers (`gen/imports` is the tier `imports` of `gen`). */
export interface MenuArea extends MenuGroup {
  tiers: MenuGroup[];
}

const byOrder = (a: CollectionEntry<'sdkDocs'>, b: CollectionEntry<'sdkDocs'>) => a.data.order - b.data.order;
const pageOf = (e: CollectionEntry<'sdkDocs'>): MenuPage => ({
  id: e.id,
  title: e.data.kind === 'header' ? (e.data.header ?? e.data.title).split('/').pop()! : e.data.title,
});

/** The menu of the SDK pages from their front matter: areas, then tiers, then pages, each level in `order`. */
export function sdkMenu(entries: readonly CollectionEntry<'sdkDocs'>[]): { overview?: MenuPage; areas: MenuArea[] } {
  const sorted = [...entries].sort(byOrder);
  const areas = new Map<string, MenuArea>();
  const area = (name: string) => {
    if (!areas.has(name)) areas.set(name, { name, order: Infinity, pages: [], tiers: [] });
    return areas.get(name)!;
  };
  for (const e of sorted) {
    if (e.data.kind === 'overview' || !e.data.area) continue;
    const a = area(e.data.area);
    const group = e.data.tier
      ? (a.tiers.find((t) => t.name === e.data.tier) ??
        a.tiers[a.tiers.push({ name: e.data.tier, order: Infinity, pages: [] }) - 1]!)
      : a;
    if (e.data.kind === 'index') {
      group.index = pageOf(e);
      group.order = e.data.order;
    } else group.pages.push(pageOf(e));
  }
  const overview = sorted.find((e) => e.data.kind === 'overview');
  const result = [...areas.values()].sort((x, y) => x.order - y.order);
  for (const a of result) a.tiers.sort((x, y) => x.order - y.order);
  return { overview: overview && pageOf(overview), areas: result };
}
