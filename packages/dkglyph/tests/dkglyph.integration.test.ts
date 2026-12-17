// Level integration: the glyph JSON of the whole real design root (every glyph of sets/digikit rendered twice, from memory and from disk). It
// grows with the catalogue, so it runs apart from the unit file, which holds the same check on a small design root.
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it, describe } from 'vitest';
import { glyphJsonOf, memorySource, nodeSource } from '@digi/dkglyph';
import { overlayFiles } from './support/overlay-files.ts';

describe('glyph JSON from a file tree', () => {
  const root = path.resolve(import.meta.dirname, '../../../sdk/design');
  /** The design root and a module folder with one glyph that imports a helper, as the paths of a browser build. */
  function tree() {
    const files = new Map<string, Uint8Array>();
    const walk = (dir: string, at: string) => {
      for (const e of readdirSync(dir, { withFileTypes: true }))
        if (e.isDirectory()) walk(path.join(dir, e.name), `${at}/${e.name}`);
        else files.set(`${at}/${e.name}`, readFileSync(path.join(dir, e.name)));
    };
    walk(root, '/digikit/sdk/design');
    overlayFiles(files);
    return {
      get(p: string) {
        const f = files.get(p);
        if (!f) throw new Error(`no file ${p}`);
        return f;
      },
      list: (dir: string) => [...files.keys()].filter((p) => p.startsWith(`${dir}/`)).toSorted(),
    };
  }

  it('is what the file system gives, with the module overlay and the helper files its glyphs import', async () => {
    const fromTree = await glyphJsonOf(memorySource(tree()), '/digikit/sdk/design', { module: '/mod' });
    const fromDisk = await glyphJsonOf(nodeSource, root, { module: undefined });
    expect(fromTree.errors).toEqual([]);
    const own = fromTree.glyphs.find((g) => g.id === 'own/dot');
    expect(own?.origin).toBe('module');
    expect(fromTree.glyphs.find((g) => g.id === 'own/quoted')?.origin).toBe('module');
    // every glyph of the set, including those that import ../wave/shape.mjs, comes out the same
    expect(fromTree.glyphs.filter((g) => g.id !== 'own/dot' && g.id !== 'own/quoted')).toEqual(fromDisk.glyphs);
  });
});
