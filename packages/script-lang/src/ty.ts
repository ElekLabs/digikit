/** The types of the language. `ctx` is what the device hands `generate`; `rng` is a seeded random number generator. */
export const TYPE_NAMES = ['int', 'bool', 'bools', 'ints', 'rng', 'ctx'] as const;
export type Ty = (typeof TYPE_NAMES)[number] | 'void';
