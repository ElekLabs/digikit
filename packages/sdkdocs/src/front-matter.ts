import { groupOfFolder, shownFolder } from './folder-groups.ts';
import type { Folder } from './folder-tree.ts';
import { pagePath } from './page-path.ts';

/** What the site needs to place a page: the menu group, the order in it and what kind of page it is. */
export interface PageMeta {
  title: string;
  /** The first folder under `dk/` (`platform`); `dk` for the headers directly in it. */
  area?: string;
  /** The folder under the area (`gen/imports` is area `gen`, tier `imports`), when there is one. */
  tier?: string;
  /** The menu group of the area. */
  group?: string;
  /** A generated page: the menu lists it after the hand-written pages of its folder. */
  generated?: boolean;
  /** An index page that the menu and the overviews do not list (`shownFolder`). */
  hidden?: boolean;
  order: number;
  kind: 'index' | 'header' | 'overview';
}

/** Where the menu places a page of `folder`: `dk/platform` is area `platform`; `dk/ui/widgets` is area `ui`, tier `widgets`. */
export function placeOf(folder: string): { area: string; tier?: string; group?: string } {
  const shown = shownFolder(folder);
  const [, area = 'dk', ...rest] = shown.split('/');
  const group = groupOfFolder(shown);
  return { area, ...(rest.length > 0 ? { tier: rest.join('/') } : {}), ...(group ? { group } : {}) };
}

/** A folder's place among all folders (`folderTree`) and a header's place among its folder's pages (1-based, in path order). */
export function pageOrders(folders: readonly Folder[]): {
  folders: Map<string, number>;
  pages: Map<string, number>;
} {
  return {
    folders: new Map(folders.map((f, i) => [f.path, i + 1])),
    pages: new Map(folders.flatMap((f) => f.listed.map((h, i): [string, number] => [pagePath(h), i + 1]))),
  };
}

/** The YAML block of a page. Every value is written as JSON, which is YAML. */
export function frontMatter(fields: Record<string, unknown>): string {
  const lines = Object.entries(fields)
    .filter(([, v]) => v !== undefined)
    .map(([k, v]) => `${k}: ${JSON.stringify(v)}`);
  return `---\n${lines.join('\n')}\n---\n\n`;
}

/** The fields of a page that `frontMatter` wrote. A page without a block has none. */
export function readFrontMatter(page: string): Record<string, unknown> {
  const block = /^---\n([\s\S]*?)\n---\n/.exec(page)?.[1];
  if (block === undefined) return {};
  return Object.fromEntries(
    block.split('\n').map((line): [string, unknown] => {
      const colon = line.indexOf(': ');
      return [line.slice(0, colon), JSON.parse(line.slice(colon + 2))];
    }),
  );
}
