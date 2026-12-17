// Vite reader of the port folders: the port files are bundled as lazy text chunks (`import.meta.glob`), so a browser or desktop build needs no file
// system at run time. See ports.ts for the rules (the node reader is ports-node.ts).
import { PORT_FILE, concernText } from './ports.ts';

export * from './ports.ts';

// `import.meta.glob` is Vite's; the apps that bundle this file have its types, this package does not (no Vite dependency).
// @ts-ignore
const raw: Record<string, () => Promise<string>> = import.meta.glob('../../../ports/*-*/**/*.toml', {
  query: '?raw',
  import: 'default',
});

const split = (path: string): [string, string] => {
  const parts = path.split('/');
  const at = parts.lastIndexOf('ports');
  return [parts[at + 1]!, parts.slice(at + 2).join('/')];
};

/** The ports the build carries: the folders that hold a `port.toml`, sorted. */
export const portIds = (): string[] =>
  [
    ...new Set(
      Object.keys(raw)
        .map(split)
        .filter(([, file]) => file === PORT_FILE)
        .map(([id]) => id),
    ),
  ].toSorted();

/** One concern file of port `id` (`usb`, `dsp/fx`). Required by default: a missing file is an error naming the port and the file. */
export async function portConcern(id: string, concern: string, optional?: false): Promise<string>;
export async function portConcern(id: string, concern: string, optional: boolean): Promise<string | undefined>;
export async function portConcern(id: string, concern: string, optional = false): Promise<string | undefined> {
  const path = Object.keys(raw).find((p) => split(p).join('/') === `${id}/${concern}.toml`);
  return concernText(id, path ? { [`${concern}.toml`]: await raw[path]!() } : {}, concern, optional);
}
