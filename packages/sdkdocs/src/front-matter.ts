import type { HeaderDoc } from './header-doc.ts';
import { folderOf } from './page-folder.ts';
import { pagePath } from './page-path.ts';

/** What the site needs to place a page: the menu group, the order in it and what kind of page it is. */
export interface PageMeta {
  title: string;
  /** The first folder under `dk/` (`platform`); `dk` for the headers directly in it. */
  area?: string;
  /** The folder under the area (`gen/imports` is area `gen`, tier `imports`), when there is one. */
  tier?: string;
  order: number;
  kind: 'index' | 'header' | 'overview';
}

/** The area and tier of a folder: `dk/platform` is area `platform`; `dk/gen/imports` is area `gen`, tier `imports`. */
export function areaTierOf(folder: string): { area: string; tier?: string } {
  const [, area = 'dk', ...rest] = folder.split('/');
  return rest.length > 0 ? { area, tier: rest.join('/') } : { area };
}

/** A folder's place among all folders and a header's place among its folder's pages (1-based, in path order). */
export function pageOrders(headers: readonly HeaderDoc[]): {
  folders: Map<string, number>;
  pages: Map<string, number>;
} {
  const folders = new Map<string, number>();
  const pages = new Map<string, number>();
  const perFolder = new Map<string, number>();
  for (const h of [...headers].toSorted((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0))) {
    const folder = folderOf(h);
    if (!folders.has(folder)) folders.set(folder, folders.size + 1);
    const n = (perFolder.get(folder) ?? 0) + 1;
    perFolder.set(folder, n);
    pages.set(pagePath(h), n);
  }
  return { folders, pages };
}

/** The YAML block of a page. Every value is written as JSON, which is YAML. */
export function frontMatter(fields: Record<string, unknown>): string {
  const lines = Object.entries(fields)
    .filter(([, v]) => v !== undefined)
    .map(([k, v]) => `${k}: ${JSON.stringify(v)}`);
  return `---\n${lines.join('\n')}\n---\n\n`;
}
