import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import type { Parser } from 'web-tree-sitter';
import { extractHeader } from './extract-header.ts';
import type { HeaderDoc } from './header-doc.ts';

function headersUnder(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((e) =>
      e.isDirectory() ? headersUnder(join(dir, e.name)) : e.name.endsWith('.h') ? [join(dir, e.name)] : [],
    )
    .toSorted();
}

/** Reads every `.h` under `includeRoot` (the SDK's `sdk/include`); a header's path is relative to it, e.g. `dk/platform/canvas.h`. */
export function readHeaders(parser: Parser, includeRoot: string): HeaderDoc[] {
  return headersUnder(includeRoot).map((file) =>
    extractHeader(parser, relative(includeRoot, file).split('\\').join('/'), readFileSync(file, 'utf8')),
  );
}
