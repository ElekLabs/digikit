/** Replaces each comment with spaces, so that all offsets stay the same. */
export function withoutComments(source: string): string {
  return source.replace(/\/\/[^\n]*/g, (comment) => ' '.repeat(comment.length));
}
