// Is a .ts/.tsx change type-only? The two versions are stripped of types with Node's strip-only transform, then comments and whitespace are
// normalised away; equal output means the change cannot alter what runs. A file the strip refuses (an enum or namespace needs a transform) or
// a text the scanner cannot read counts as changed: the answer errs towards selecting.
import { stripTypeScriptTypes } from 'node:module';

const WORD = /[A-Za-z0-9_$)\]}]/;

/** `code` without comments, whitespace runs collapsed to one space; strings, templates and regex literals are kept as written. Null when unreadable. */
export const normalise = (code: string): string | null => {
  let out = '';
  let i = 0;
  const n = code.length;
  let lastSignificant = '';
  const quoted = (quote: string) => {
    const start = i++;
    while (i < n && code[i] !== quote) i += code[i] === '\\' ? 2 : 1;
    if (i >= n) return false;
    i++;
    out += code.slice(start, i);
    return true;
  };
  const template = () => {
    const start = i++;
    let depth = 0;
    while (i < n) {
      const c = code[i] as string;
      if (c === '\\') i += 2;
      else if (depth === 0 && c === '`') {
        i++;
        out += code.slice(start, i);
        return true;
      } else if (c === '$' && code[i + 1] === '{') {
        depth++;
        i += 2;
      } else if (depth > 0 && c === '{') {
        depth++;
        i++;
      } else if (depth > 0 && c === '}') {
        depth--;
        i++;
      } else i++;
    }
    return false;
  };
  while (i < n) {
    const c = code[i] as string;
    if (/\s/.test(c)) {
      while (i < n && /\s/.test(code[i] as string)) i++;
      if (out && !out.endsWith(' ')) out += ' ';
      continue;
    }
    if (c === '/' && code[i + 1] === '/') {
      while (i < n && code[i] !== '\n') i++;
      continue;
    }
    if (c === '/' && code[i + 1] === '*') {
      const end = code.indexOf('*/', i + 2);
      if (end < 0) return null;
      i = end + 2;
      if (out && !out.endsWith(' ')) out += ' ';
      continue;
    }
    if (c === '"' || c === "'") {
      if (!quoted(c)) return null;
      lastSignificant = c;
      continue;
    }
    if (c === '`') {
      if (!template()) return null;
      lastSignificant = c;
      continue;
    }
    if (c === '/' && !WORD.test(lastSignificant)) {
      // a regex literal: up to the closing slash outside a character class
      const start = i++;
      let inClass = false;
      while (i < n && code[i] !== '\n' && (inClass || code[i] !== '/')) {
        if (code[i] === '\\') i++;
        else if (code[i] === '[') inClass = true;
        else if (code[i] === ']') inClass = false;
        i++;
      }
      if (i >= n || code[i] !== '/') return null;
      i++;
      out += code.slice(start, i);
      lastSignificant = ')';
      continue;
    }
    out += c;
    lastSignificant = c;
    i++;
  }
  return out.trim();
};

/** True when `before` and `after` (TypeScript sources) differ only in types, comments and whitespace. */
export const typeOnlyChange = (before: string | undefined, after: string | undefined): boolean => {
  if (before === undefined || after === undefined) return false;
  try {
    const a = normalise(stripTypeScriptTypes(before, { mode: 'strip' }));
    const b = normalise(stripTypeScriptTypes(after, { mode: 'strip' }));
    return a !== null && b !== null && a === b;
  } catch {
    return false;
  }
};
