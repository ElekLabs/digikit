/** The description of a script: its first line, when that line is a comment. A list of scripts shows it. */
import { MAX_DESCRIPTION_BYTES } from './gen/limits.ts';

/** A longer line is cut at a word. */
export function descriptionOf(source: string): string {
  const line = /^\s*\/\/(.*)/.exec(source)?.[1]?.replaceAll('\0', '').trim() ?? '';
  const bytes = (text: string) => new TextEncoder().encode(text).length;
  let out = line;
  while (bytes(out) > MAX_DESCRIPTION_BYTES) {
    const space = out.lastIndexOf(' ');
    out = space > 0 ? out.slice(0, space).trimEnd() : [...out].slice(0, -1).join('');
  }
  return out;
}
