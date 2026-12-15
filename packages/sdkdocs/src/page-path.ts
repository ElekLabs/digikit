import type { HeaderDoc } from './header-doc.ts';

/** Where a header's page goes under the output directory: `dk/platform/canvas.h` -> `dk/platform/canvas.md`. */
export function pagePath(header: HeaderDoc): string {
  return header.path.replace(/\.h$/, '.md');
}
