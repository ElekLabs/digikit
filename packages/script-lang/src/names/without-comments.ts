/** Replaces each comment with spaces, so that all offsets stay the same. A quoted name stays. */
export function withoutComments(source: string): string {
  return source.replace(/"[^"\n]*"|\/\/[^\n]*/g, (found) => (found.startsWith('"') ? found : ' '.repeat(found.length)));
}
