/** Where a design root's files come from: the Node file system (`nodeSource`) or the files of a browser module build (`memorySource`). */
export interface FileSource {
  /** The text of a file, or undefined when there is none. */
  text(file: string): string | undefined;
  /** The entries directly in a folder, or undefined when it is not a folder. */
  entries(dir: string): Array<{ name: string; isDirectory: boolean }> | undefined;
  /** The module namespace of a `.glyph.mjs` file, which may import helper files next to it. */
  load(file: string): Promise<{ default?: unknown }>;
}

/** Join path parts with `/`, the separator of every source (Node takes it on all platforms). */
export function join(...parts: string[]): string {
  return parts
    .filter((p) => p !== '')
    .join('/')
    .replace(/\/{2,}/g, '/');
}

export function baseName(file: string): string {
  return file.slice(file.lastIndexOf('/') + 1);
}

export function isDirectory(source: FileSource, dir: string): boolean {
  return source.entries(dir) !== undefined;
}
