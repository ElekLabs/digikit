// The site's local sample folder (`SampleFileHost`): the folder the user picks with the File System Access directory picker (Chrome, Edge).
// A root is an opaque id (`dir:<random>/<folder name>`) of a handle kept in the injected store, so a reload remembers the folder. The id ends in the folder name so the pane's last-segment label shows it; the store is keyed by the whole id (older ids without the name still resolve). After a reload the browser asks
// again before it lets the page read (permission 'prompt'); that question needs a click, so `list` and `read` only say "choose the folder
// again" and the Choose button (`pickFolder`) asks inside its click.
import type { ValueStore } from '../blob-store.ts';
import type { FsHost } from './host.ts';

export type SampleFolderHost = Pick<FsHost, 'pickFolder' | 'list' | 'read'>;

/** The part of a File System Access file handle the folder uses. */
export interface SampleFile {
  kind: 'file';
  name: string;
  getFile(): Promise<{
    size: number;
    slice(start: number, end: number): { arrayBuffer(): Promise<ArrayBuffer> };
    arrayBuffer(): Promise<ArrayBuffer>;
  }>;
}

/** The part of a File System Access directory handle the folder uses. */
export interface SampleDirectory {
  kind: 'directory';
  name: string;
  entries(): AsyncIterable<[string, SampleFile | SampleDirectory]>;
  getDirectoryHandle(name: string): Promise<SampleDirectory>;
  getFileHandle(name: string): Promise<SampleFile>;
  queryPermission(options: { mode: 'read' }): Promise<'granted' | 'denied' | 'prompt'>;
  requestPermission(options: { mode: 'read' }): Promise<'granted' | 'denied' | 'prompt'>;
}

export interface BrowserSampleFolderDeps {
  /** The handles by root id; a reload finds the folder again. */
  handles: ValueStore<SampleDirectory>;
  /** `window.showDirectoryPicker` bound to the window. It rejects with an `AbortError` when the user cancels. */
  pickDirectory: (options: { id: string; mode: 'read'; startIn?: SampleDirectory }) => Promise<SampleDirectory>;
}

const CHOOSE_AGAIN = 'The browser needs your permission to read the samples folder. Choose the folder again.';

export function createBrowserSampleFolder({ handles, pickDirectory }: BrowserSampleFolderDeps): SampleFolderHost {
  /** The folder of `root` when the browser lets the page read it now. */
  async function granted(root: string): Promise<SampleDirectory> {
    const dir = await handles.get(root);
    if (!dir || (await dir.queryPermission({ mode: 'read' })) !== 'granted') throw new Error(CHOOSE_AGAIN);
    return dir;
  }

  async function directoryAt(root: string, rel: string): Promise<SampleDirectory> {
    let dir = await granted(root);
    for (const name of rel.split('/').filter(Boolean)) dir = await dir.getDirectoryHandle(name);
    return dir;
  }

  async function fileAt(root: string, rel: string) {
    const parts = rel.split('/').filter(Boolean);
    const name = parts.pop();
    if (!name) throw new Error('No file named.');
    return (await (await directoryAt(root, parts.join('/'))).getFileHandle(name)).getFile();
  }

  return {
    async pickFolder({ start }) {
      const known = start ? await handles.get(start) : undefined;
      if (start && known && (await known.queryPermission({ mode: 'read' })) === 'prompt') {
        if ((await known.requestPermission({ mode: 'read' })) === 'granted') return start;
      }
      let dir: SampleDirectory;
      try {
        dir = await pickDirectory({ id: 'digikit-samples', mode: 'read', ...(known ? { startIn: known } : {}) });
      } catch (e) {
        if (e instanceof Error && e.name === 'AbortError') return null;
        throw e;
      }
      const root = `dir:${crypto.randomUUID()}/${dir.name}`;
      await handles.put(root, dir);
      return root;
    },
    async list(root, rel) {
      const out: { name: string; kind: 'file' | 'folder'; size: number }[] = [];
      for await (const [name, entry] of (await directoryAt(root, rel)).entries()) {
        out.push(
          entry.kind === 'directory'
            ? { name, kind: 'folder', size: 0 }
            : { name, kind: 'file', size: (await entry.getFile()).size },
        );
      }
      return out;
    },
    async read(root, rel, head) {
      const file = await fileAt(root, rel);
      return head === null ? file.arrayBuffer() : file.slice(0, head).arrayBuffer();
    },
  };
}
