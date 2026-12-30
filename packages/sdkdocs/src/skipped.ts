/** What the extractor saw in a header and left out, so the totals can be read honestly. */
export interface Skipped {
  /** `#define` constants with a value and function-like macros (a bare `#define GUARD` is not counted). */
  macros: number;
  /** Declarations that are not functions or types: `extern`/`static const` data. */
  data: number;
  /** `#else`/`#elif` branches: the first branch is read, the alternatives are not. */
  alternatives: number;
  /** `#if`/`#ifdef` blocks inside a struct or enum body, with the members in them. */
  bodyConditionals: number;
}

export const noSkipped = (): Skipped => ({
  macros: 0,
  data: 0,
  alternatives: 0,
  bodyConditionals: 0,
});

export function addSkipped(into: Skipped, from: Skipped): void {
  into.macros += from.macros;
  into.data += from.data;
  into.alternatives += from.alternatives;
  into.bodyConditionals += from.bodyConditionals;
}
