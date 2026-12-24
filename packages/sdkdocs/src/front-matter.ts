import type { Folder } from './folder-tree.ts';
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

/** The area and tier of a folder: `dk/platform` is area `platform`; `dk/ui/gen/imports` is area `ui`, tier `gen`. */
export function areaTierOf(folder: string): { area: string; tier?: string } {
  const [, area = 'dk', ...rest] = folder.split('/');
  return rest.length > 0 ? { area, tier: rest.join('/') } : { area };
}

/** A folder's place among all folders (`folderTree`) and a header's place among its folder's pages (1-based, in path order). */
export function pageOrders(folders: readonly Folder[]): {
  folders: Map<string, number>;
  pages: Map<string, number>;
} {
  return {
    folders: new Map(folders.map((f, i) => [f.path, i + 1])),
    pages: new Map(folders.flatMap((f) => f.headers.map((h, i): [string, number] => [pagePath(h), i + 1]))),
  };
}

/** The YAML block of a page. Every value is written as JSON, which is YAML. */
export function frontMatter(fields: Record<string, unknown>): string {
  const lines = Object.entries(fields)
    .filter(([, v]) => v !== undefined)
    .map(([k, v]) => `${k}: ${JSON.stringify(v)}`);
  return `---\n${lines.join('\n')}\n---\n\n`;
}
