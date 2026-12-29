import type { HeaderDoc } from './header-doc.ts';
import { pagePath } from './page-path.ts';

/** The folder of a header's page (`dk/platform`): its index page is `<folder>/index.md`. */
export function folderOf(header: HeaderDoc): string {
  return pagePath(header).split('/').slice(0, -1).join('/');
}

/** Whether a header is generated (under `gen/` or `dk/shared/`) and not written by hand. */
export function isGenerated(header: HeaderDoc): boolean {
  return header.path.startsWith('dk/shared/') || header.path.includes('/gen/');
}
