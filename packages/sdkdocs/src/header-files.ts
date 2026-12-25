import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import type { Parser } from 'web-tree-sitter';
import { includesOf } from './c-includes.ts';
import { extractHeader } from './extract-header.ts';
import type { HeaderDoc } from './header-doc.ts';

function headersUnder(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((e) =>
      e.isDirectory() ? headersUnder(join(dir, e.name)) : e.name.endsWith('.h') ? [join(dir, e.name)] : [],
    )
    .toSorted();
}

/** The SDK headers that `sdk/src/<folder>/<name>.c`, the shared source of `dk/<folder>/<name>.h`, includes (not the header itself). */
function sourceIncludes(parser: Parser, includeRoot: string, header: string): string[] {
  const source = join(includeRoot, '../src', header.replace(/^dk\//, '').replace(/\.h$/, '.c'));
  if (!existsSync(source)) return [];
  return includesOf(parser, readFileSync(source, 'utf8')).filter((p) => p.startsWith('dk/') && p !== header);
}

/** Reads every `.h` under `includeRoot` (the SDK's `sdk/include`); a header's path is relative to it, e.g. `dk/platform/canvas.h`. */
export function readHeaders(parser: Parser, includeRoot: string): HeaderDoc[] {
  return headersUnder(includeRoot).map((file) => {
    const header = relative(includeRoot, file).split('\\').join('/');
    return {
      ...extractHeader(parser, header, readFileSync(file, 'utf8')),
      sourceIncludes: sourceIncludes(parser, includeRoot, header),
    };
  });
}
