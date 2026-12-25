/** Words of header and folder names that are written in capitals. */
const acronyms = new Set(['dsp', 'fx', 'lfo', 'pcm', 'sdhc', 'ui', 'usb']);
/** Folders whose name does not say what they are for. */
const folderNames: Record<string, string> = { ui: 'Design system', gen: 'Generated' };

/** Headers whose file name does not say what they are. */
const headerNames: Record<string, string> = {
  'dk/design/glyph.h': 'Glyph type',
  'dk/ui/ui.h': 'Design system include',
};
/**
 * A header's page title. A generated `gen/imports.h` is named after its folder: its own name says nothing to a reader. A header whose
 * functions all start with its folder and its own name (`dk_sample_picker_init`) is named with both: "Sample picker".
 */
export function headerName(path: string, functions: readonly string[] = []): string {
  const parts = path.split('/');
  const file = (parts.at(-1) ?? path).replace(/\.h$/, '');
  if (file === 'imports' && parts.at(-2) === 'gen') return `${folderName(parts.slice(0, -2).join('/'))} functions`;
  if (headerNames[path]) return headerNames[path];
  const full = `${parts.at(-2)}_${file}`;
  const named = functions.length > 0 && functions.every((f) => `${f}_`.startsWith(`dk_${full}_`));
  return readableName(named ? full : file);
}

/** Folders whose name is the plural of what their pages document. */
const nouns: Record<string, string> = {
  components: 'component',
  controls: 'control',
  screens: 'screen',
  widgets: 'widget',
};

/** What `count` pages of a folder are: `widgets` in a folder whose name says it, else `pages`. */
export function pageNoun(folder: string, count: number): string {
  const noun = nouns[folder.split('/').at(-1) ?? ''] ?? 'page';
  return count === 1 ? noun : `${noun}s`;
}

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
