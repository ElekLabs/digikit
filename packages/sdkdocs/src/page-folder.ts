import type { HeaderDoc } from './header-doc.ts';
import { pagePath } from './page-path.ts';

/** The folder of a header's page (`dk/platform`): its index page is `<folder>/index.md`. */
export function folderOf(header: HeaderDoc): string {
  return pagePath(header).split('/').slice(0, -1).join('/');
}

/** What the folder is called in an index: `dk/platform` is `platform`, `dk` stays `dk`. */
export function folderLabel(folder: string): string {
  return folder.includes('/') ? folder.split('/').slice(1).join('/') : folder;
}
