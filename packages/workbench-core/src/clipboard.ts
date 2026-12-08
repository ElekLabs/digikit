/** The clipboard, for a click; a blocked clipboard changes nothing. */
export async function copyToClipboard(text: string): Promise<void> {
  await navigator.clipboard?.writeText(text);
}
