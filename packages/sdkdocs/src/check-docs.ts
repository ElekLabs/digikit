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

/**
 * The headers whose missing docs fail the check: a path ending in `/` covers the folder, any other path is one header.
 * Every other header reports only. Add a folder here when its headers are fully documented.
 */
export const ENFORCED_DOC_PATHS: readonly string[] = ['dk/ui/', 'dk/platform/canvas.h', 'dk/platform/sub_canvas.h'];

/** Covered headers that are not yet documented. Remove each one when its docs land; the list ends empty. */
export const EXEMPT_DOC_PATHS: readonly string[] = ['dk/ui/controls/focus.h', 'dk/ui/components/browser_list.h'];

/** Whether a header (a path under `sdk/include`) must have no missing doc. */
export function isDocEnforced(
  header: string,
  covered: readonly string[] = ENFORCED_DOC_PATHS,
  exempt: readonly string[] = EXEMPT_DOC_PATHS,
): boolean {
  if (exempt.includes(header)) return false;
  return covered.some((c) => (c.endsWith('/') ? header.startsWith(c) : header === c));
}

/** The missing docs that fail the check. */
export function enforcedMissing(
  check: DocCheck,
  covered: readonly string[] = ENFORCED_DOC_PATHS,
  exempt: readonly string[] = EXEMPT_DOC_PATHS,
): MissingDoc[] {
  return check.missing.filter((m) => isDocEnforced(m.header, covered, exempt));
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
