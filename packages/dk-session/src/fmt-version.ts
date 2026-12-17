// A packed runtime or module version as text.

/** A version packed major << 16 | minor << 8 | patch, as `major.minor.patch`. */
export const fmtVersion = (packed: number): string => `${packed >>> 16}.${(packed >>> 8) & 255}.${packed & 255}`;
