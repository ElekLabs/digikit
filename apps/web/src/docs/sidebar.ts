/** The Starlight menu, from the generator's data: the front matter of the generated pages. */
import fs from 'node:fs';
import path from 'node:path';
import { sdkHref, sdkPageIds } from './sdk-route.mjs';
import { type Entry, type MenuGroup, type MenuPage, type MenuSection, sdkMenu } from './sdk-tree';

/** The front matter of a generated page: one `key: JSON` per line (sdkdocs `frontMatter`). */
function frontMatterOf(file: string): Entry['data'] {
  const block = /^---\n([\s\S]*?)\n---\n/.exec(fs.readFileSync(file, 'utf8'))?.[1] ?? '';
  return Object.fromEntries(
    block.split('\n').map((line) => {
      const colon = line.indexOf(': ');
      return [line.slice(0, colon), JSON.parse(line.slice(colon + 2))];
    }),
  ) as Entry['data'];
}

// Starlight adds the base path to these links itself
const link = (label: string, p: MenuPage) => ({ label, link: sdkHref('/', p.id) });

interface Group {
  label: string;
  collapsed: boolean;
  items: (Group | { label: string; link: string })[];
}

// folders first, then pages; only the group of the current page is open (Starlight opens it)
const itemsOf = (g: MenuGroup): Group['items'] => [
  ...(g.index ? [link('Overview', g.index)] : []),
  ...g.groups.map(group),
  ...g.pages.map((p) => link(p.title, p)),
  ...g.generated.map((p) => link(p.title, p)),
];
const group = (g: MenuGroup): Group => ({ label: g.name, collapsed: true, items: itemsOf(g) });
// a menu group of one folder with its own name (the design system) lists that folder's folders and pages
const section = (s: MenuSection): Group => {
  const only = s.areas.length === 1 && s.areas[0]?.name === s.name ? s.areas[0] : undefined;
  return { label: s.name, collapsed: true, items: only ? itemsOf(only) : s.areas.map(group) };
};

export function docsSidebar(root: string) {
  const entries = [...sdkPageIds(root)].map((id) => ({ id, data: frontMatterOf(path.join(root, `${id}.md`)) }));
  const { overview, areas, sections } = sdkMenu(entries);
  // a hand-written page (src/pages/docs) takes an entry here: `{ label, link: '/docs/<name>/' }`
  return [
    {
      label: 'SDK documentation',
      items: [...(overview ? [link('Overview', overview)] : []), ...areas.map(group), ...sections.map(section)],
    },
  ];
}
