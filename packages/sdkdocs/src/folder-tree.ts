import type { HeaderDoc } from './header-doc.ts';
import { groupOfFolder, groupRank, shownFolder } from './folder-groups.ts';
import { folderOf, isGenerated } from './page-folder.ts';

const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** A folder of the SDK: its own headers (none for a folder of subfolders only), in path order. */
export interface Folder {
  path: string;
  headers: HeaderDoc[];
  /** The pages its menu entry and overviews list (`shownFolder`): the hand-written ones, then the generated ones. */
  listed: HeaderDoc[];
  /** Every header in the folder and below it. */
  all: HeaderDoc[];
}

/**
 * Every folder below `dk/`, and `dk` itself when it has headers, in the order of the menu and the overviews: the design system (`dk/ui`) first (its
 * folders by the number of headers with a picture), then by menu group; in a group a folder with generated headers only is last, then by path.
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
    listed: sorted
      .filter((h) => shownFolder(folderOf(h)) === path)
      // hand-written before generated, and the folder's own before those shown here from another folder
      .toSorted(
        (a, b) =>
          Number(isGenerated(a)) - Number(isGenerated(b)) ||
          Number(folderOf(a) !== path) - Number(folderOf(b) !== path),
      ),
    all: sorted.filter((h) => folderOf(h) === path || (path !== 'dk' && folderOf(h).startsWith(`${path}/`))),
  }));
  const rank = (f: Folder) => [
    groupRank(groupOfFolder(shownFolder(f.path))),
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
