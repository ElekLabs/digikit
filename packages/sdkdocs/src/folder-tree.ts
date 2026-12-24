import type { HeaderDoc } from './header-doc.ts';
import { folderOf, isGenerated } from './page-folder.ts';

const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** A folder of the SDK: its own headers (none for a folder of subfolders only), in path order. */
export interface Folder {
  path: string;
  headers: HeaderDoc[];
  /** Every header in the folder and below it. */
  all: HeaderDoc[];
}

/**
 * Every folder below `dk/`, and `dk` itself when it has headers, in the order of the menu and the overviews: the design system (`dk/ui`) first,
 * then by the number of headers with a picture, then by path; a folder with generated headers only is last.
 */
export function folderTree(headers: readonly HeaderDoc[], pictured: (h: HeaderDoc) => boolean): Folder[] {
  const sorted = [...headers].toSorted((a, b) => compare(a.path, b.path));
  const paths = new Set(
    sorted.map(folderOf).flatMap((f) => {
      const parts = f.split('/');
      return parts.length < 2 ? [f] : parts.slice(1).map((_, i) => parts.slice(0, i + 2).join('/'));
    }),
  );
  const folders = [...paths].map((path) => ({
    path,
    headers: sorted.filter((h) => folderOf(h) === path),
    all: sorted.filter((h) => folderOf(h) === path || (path !== 'dk' && folderOf(h).startsWith(`${path}/`))),
  }));
  const rank = (f: Folder) => [
    f.all.every(isGenerated) ? 1 : 0,
    f.path === 'dk/ui' || f.path.startsWith('dk/ui/') ? 0 : 1,
    // only inside the design system: elsewhere the path decides
    f.path === 'dk/ui' ? -Infinity : f.path.startsWith('dk/ui/') ? -f.all.filter(pictured).length : 0,
  ];
  return folders.toSorted((a, b) => {
    const x = rank(a);
    const y = rank(b);
    const i = x.findIndex((v, n) => v !== y[n]);
    return i < 0 ? compare(a.path, b.path) : (x[i] ?? 0) - (y[i] ?? 0);
  });
}
