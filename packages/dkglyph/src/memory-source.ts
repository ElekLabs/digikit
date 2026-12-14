import { type FileSource, join } from './source.ts';

/** The files of a browser module build (the `BuildTree` of workbench-core): absolute paths to bytes. */
export interface FileTree {
  get(path: string): Uint8Array;
  /** The paths of the files under a folder, at any depth, sorted; empty for a folder that is not there. */
  list(dir: string): string[];
}

const dec = new TextDecoder();
const IMPORT = /(\bfrom\s*|\bimport\s*)(['"])(\.{1,2}\/[^'"]+)\2/g;

function resolve(from: string, spec: string): string {
  const parts = from.slice(0, from.lastIndexOf('/')).split('/');
  for (const p of spec.split('/')) {
    if (p === '..') parts.pop();
    else if (p !== '.') parts.push(p);
  }
  return parts.join('/');
}

/**
 * A source over a file tree. A glyph file is run as a `data:` module: its relative imports are rewritten, depth first, to the `data:` URL of
 * the helper they name, so no file system or bundler is needed.
 */
export function memorySource(tree: FileTree): FileSource {
  const read = (file: string): string | undefined => {
    try {
      return dec.decode(tree.get(file));
    } catch {
      return undefined;
    }
  };
  function dataUrl(file: string, chain: string[]): string {
    if (chain.includes(file)) throw new Error(`${file}: circular import`);
    const code = read(file);
    if (code === undefined) throw new Error(`no file ${file}`);
    const linked = code.replace(IMPORT, (_all, head: string, quote: string, spec: string) => {
      const url = dataUrl(resolve(file, spec), [...chain, file]);
      return `${head}${quote}${url}${quote}`;
    });
    // encodeURIComponent leaves quotes alone, and the URL of a helper sits inside a quoted import specifier of its importer
    return `data:text/javascript;charset=utf-8,${encodeURIComponent(linked).replace(/['"]/g, (q) => (q === "'" ? '%27' : '%22'))}`;
  }
  return {
    text: read,
    entries(dir) {
      const prefix = join(dir, '/');
      const names = new Map<string, boolean>();
      for (const p of tree.list(dir)) {
        const rest = p.slice(prefix.length);
        const slash = rest.indexOf('/');
        if (slash < 0) names.set(rest, names.get(rest) ?? false);
        else names.set(rest.slice(0, slash), true);
      }
      return names.size ? [...names].map(([name, isDirectory]) => ({ name, isDirectory })) : undefined;
    },
    load: (file) => import(/* @vite-ignore */ dataUrl(file, [])),
  };
}
