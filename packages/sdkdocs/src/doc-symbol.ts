import type { EnumSymbol } from './enum-symbol.ts';
import type { EnumeratorSymbol } from './enumerator-symbol.ts';
import type { FunctionSymbol } from './function-symbol.ts';
import type { MemberSymbol } from './member-symbol.ts';
import type { StructSymbol } from './struct-symbol.ts';
import type { TypedefSymbol } from './typedef-symbol.ts';

/** A symbol that stands on a header's page. */
export type DocSymbol = FunctionSymbol | StructSymbol | EnumSymbol | TypedefSymbol;

/** Any documented thing, members included. */
export type AnySymbol = DocSymbol | MemberSymbol | EnumeratorSymbol;

/** Every symbol of a page in source order, members after their owner. */
export function flatten(symbols: readonly DocSymbol[]): AnySymbol[] {
  return symbols.flatMap((s): AnySymbol[] => (s.kind === 'struct' || s.kind === 'enum' ? [s, ...s.members] : [s]));
}
