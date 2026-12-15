import { flatten } from './doc-symbol.ts';
import type { HeaderDoc } from './header-doc.ts';
import { addSkipped, noSkipped, type Skipped } from './skipped.ts';

export interface MissingDoc {
  header: string;
  name: string;
  kind: string;
  line: number;
}

export interface ParamMismatch {
  header: string;
  symbol: string;
  /** The documented name that is not a parameter. */
  param: string;
  /** The real parameter names. */
  actual: string[];
  line: number;
}

export interface DocCheck {
  symbols: number;
  documented: number;
  missing: MissingDoc[];
  mismatches: ParamMismatch[];
  parseErrors: number;
  skipped: Skipped;
}

/** Counts the public symbols, lists those without a doc comment, and the `@param` names that match no parameter. */
export function checkDocs(headers: readonly HeaderDoc[]): DocCheck {
  const out: DocCheck = {
    symbols: 0,
    documented: 0,
    missing: [],
    mismatches: [],
    parseErrors: 0,
    skipped: noSkipped(),
  };
  for (const h of headers) {
    out.parseErrors += h.parseErrors;
    addSkipped(out.skipped, h.skipped);
    for (const s of flatten(h.symbols)) {
      out.symbols++;
      if (s.doc && s.doc.description.trim() !== '') out.documented++;
      else out.missing.push({ header: h.path, name: s.name, kind: s.kind, line: s.line });
      if (!s.doc || s.kind === 'struct' || s.kind === 'enum' || s.kind === 'enumerator') continue;
      const callable = 'callable' in s ? s.callable : undefined;
      if (!callable) continue;
      const actual = callable.params.flatMap((p) => (p.name ? [p.name] : []));
      for (const p of s.doc.params) {
        if (!actual.includes(p.name))
          out.mismatches.push({
            header: h.path,
            symbol: s.name,
            param: p.name,
            actual,
            line: s.line,
          });
      }
    }
  }
  return out;
}
