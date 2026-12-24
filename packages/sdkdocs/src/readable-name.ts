/** Words of header and folder names that are written in capitals. */
const acronyms = new Set(['dsp', 'fx', 'lfo', 'pcm', 'sdhc', 'ui', 'usb']);
/** Folders whose name does not say what they are for. */
const folderNames: Record<string, string> = { ui: 'Design system', gen: 'Generated' };

/** A header or folder name as words: `title_bar` is `Title bar`, `usb_bulk` is `USB bulk`. */
export function readableName(name: string): string {
  const words = name.split('_').map((w) => (acronyms.has(w) ? w.toUpperCase() : w));
  return sentenceCase(words.join(' '));
}

/** What a folder is called: its own name (`dk/ui/gen` is `Generated`). */
export function folderName(folder: string): string {
  const leaf = folder.split('/').at(-1) ?? folder;
  return folderNames[leaf] ?? readableName(leaf);
}

/** The text with a capital first letter, when it starts with an ordinary word; an identifier (`dk_x`, `size()`) keeps its case. */
export function sentenceCase(text: string): string {
  return /^([a-z]{2,}|a)(?=[\s,.:;']|$)/.test(text) ? `${text[0]?.toUpperCase() ?? ''}${text.slice(1)}` : text;
}
