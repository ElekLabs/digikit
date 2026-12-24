import type { DocSymbol } from './doc-symbol.ts';
import type { HeaderDoc } from './header-doc.ts';
import { headerNames, readableName } from './readable-name.ts';

/** The symbols of a page under its two sections. */
export function sectionsOf(header: HeaderDoc): { functions: DocSymbol[]; types: DocSymbol[] } {
  return {
    functions: header.symbols.filter((s) => s.kind === 'function'),
    types: header.symbols.filter((s) => s.kind !== 'function'),
  };
}

/** The text of every heading of a page in order: the title, `Functions`, its symbols, `Types`, its symbols. Anchors are the slugs of these. */
export function headingTexts(header: HeaderDoc): { text: string; symbol: DocSymbol | undefined }[] {
  const { functions, types } = sectionsOf(header);
  return [
    { text: titleOf(header), symbol: undefined },
    ...(functions.length > 0 ? [{ text: 'Functions', symbol: undefined }] : []),
    ...functions.map((symbol) => ({ text: symbol.name, symbol })),
    ...(types.length > 0 ? [{ text: 'Types', symbol: undefined }] : []),
    ...types.map((symbol) => ({ text: symbol.name, symbol })),
  ];
}

/** The page title heading text. */
export function titleOf(header: HeaderDoc): string {
  return headerNames[header.path] ?? readableName((header.path.split('/').at(-1) ?? header.path).replace(/\.h$/, ''));
}
