/** The text with a capital first letter. The device writes the name of a param in this way. */
export function capitalFirst(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
