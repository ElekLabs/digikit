// The mocked commands take untyped wire arguments: each reads the fields it names through these, which narrow instead of asserting.

/** The own fields of an object value; anything else has none. */
export const fields = (value: unknown): Record<string, unknown> =>
  typeof value === 'object' && value !== null ? Object.fromEntries(Object.entries(value)) : {};

/** A field as text, as `String(value)` reads it. */
export const text = (value: unknown): string => String(value);

/** A field as a number, as `Number(value)` reads it. */
export const num = (value: unknown): number => Number(value);
