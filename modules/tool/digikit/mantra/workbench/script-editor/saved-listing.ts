/** The saved scripts that the file names of mantra's folder show: `<name>.gen` (text) and `<name>.script` (compiled). */
export const TEXT = '.gen';
export const COMPILED = '.script';

export interface SavedScript {
  name: string;
  hasText: boolean;
  /** False when the device has nothing to play: a save broke off. */
  hasScript: boolean;
  /** The compiled files first. */
  files: readonly string[];
}

/** The card can hold two spellings of one name; the device takes the first compiled one, so it leads. */
export function scriptsIn(names: readonly string[]): SavedScript[] {
  const found = names.flatMap((file) => {
    const suffix = [COMPILED, TEXT].find((end) => file.endsWith(end) && file.length > end.length);
    return suffix ? [{ file, suffix, name: file.slice(0, -suffix.length) }] : [];
  });
  const byOrder = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
  found.sort((a, b) => Number(a.suffix === TEXT) - Number(b.suffix === TEXT) || byOrder(a.name, b.name));
  const byName = new Map<string, typeof found>();
  for (const file of found) {
    const key = file.name.toLowerCase();
    byName.set(key, [...(byName.get(key) ?? []), file]);
  }
  return [...byName.values()]
    .map((files) => ({
      name: files[0]!.name,
      hasText: files.some((f) => f.suffix === TEXT),
      hasScript: files.some((f) => f.suffix === COMPILED),
      files: files.map((f) => f.file),
    }))
    .toSorted((a, b) => byOrder(a.name, b.name));
}
