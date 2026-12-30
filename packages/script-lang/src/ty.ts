/** The types of the language. `ctx` holds the inputs of `generate`; `rng` is a seeded random generator. */
export const TYPE_NAMES = ['int', 'bool', 'bools', 'ints', 'rng', 'ctx'] as const;
export type Ty = (typeof TYPE_NAMES)[number] | 'void';
