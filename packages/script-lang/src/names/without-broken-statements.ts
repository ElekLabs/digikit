/** Leaves out each statement of a function that does not parse, so that one broken line does not hide the others. */
import { parsed } from './read-declarations.ts';

/** `code` starts with the function header and ends after a `;`, `{` or `}`. */
export function withoutBrokenStatements(code: string): string {
  const [header, ...pieces] = code.split(/(?<=[;{}])/);
  return header + pieces.map(kept).join('');
}

function kept(piece: string): string {
  if (piece.endsWith('}')) return '}';
  // a line without its `;` joins the next statement, so also try the piece from each later line
  const lines = piece.split('\n');
  for (let first = 0; first < lines.length; first++) {
    const statement = lines.slice(first).join('\n');
    if (parses(statement)) return `\n${statement}`;
  }
  if (!piece.endsWith('{')) return '';
  // the braces must stay in pairs
  return /^\s*else\b/.test(piece) ? ' else if true {' : ' if true {';
}

/** `statement` ends with `;`, or with the `{` of its block. */
function parses(statement: string): boolean {
  const block = statement.endsWith('{') ? '}' : '';
  const before = /^\s*else\b/.test(statement) ? 'if true {} ' : '';
  return parsed(`fn f() { ${before}${statement}${block} }`) !== undefined;
}
