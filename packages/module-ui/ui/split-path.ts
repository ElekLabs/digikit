// How PathText shortens a path.

/** The text to the left of the last two segments, and those segments. A short path is all tail. */
export function splitPath(path: string): { head: string; tail: string } {
  const separator = path.includes('\\') && !path.includes('/') ? '\\' : '/';
  const parts = path.split(separator);
  if (parts.length <= 3) return { head: '', tail: path };
  const tail = separator + parts.slice(-2).join(separator);
  return { head: parts.slice(0, -2).join(separator), tail };
}
