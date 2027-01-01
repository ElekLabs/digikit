/** The rule of a saved script's name, the same as on the device (src/c/generator/script_name.c). */
export const MAX_NAME = 20;

/** Names that differ in letter case only are one name. */
export const sameName = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Why `name` cannot be the name of a saved script, or undefined. `shipped` are the scripts that come with mantra. */
export function scriptNameProblem(name: string, shipped: readonly string[]): string | undefined {
  if (!name.trim()) return 'Type a name.';
  if (name.length > MAX_NAME) return `Use at most ${MAX_NAME} characters.`;
  if (!/^[A-Za-z0-9 _-]+$/.test(name)) return 'Use only letters, digits, spaces, - and _.';
  if (shipped.some((other) => sameName(other, name))) return 'A script that comes with Mantra has this name.';
  return undefined;
}
