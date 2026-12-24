import { readFileSync } from 'node:fs';
import path from 'node:path';
import { storiesOfHeader, type HeaderStories } from './header-stories.ts';
import { scalePng } from './scale-png.ts';
import type { StoryEntry, StoryManifest } from './story-manifest.ts';

/** The factor the goldens are shown at (a 128 x 64 story becomes 512 x 256). */
const SCALE = 4;

/** One image of a story on the page: the asset path under the output folder, and the devices it stands for. */
export interface StoryImage {
  asset: string;
  devices: string[];
}

/**
 * The story images of the docs. A page shows the first example of its header at the top, the other examples in a gallery and the contract story last;
 * a Doxygen `@image html <story-name>` places one story where the comment is. A story shows as one image when every device's golden is the same, else as one per
 * device side by side; the first device of the manifest is the default.
 */
export class StoryImages {
  private readonly stories = new Map<string, StoryEntry>();
  private readonly used = new Map<string, Buffer>();
  private readonly manifest: StoryManifest;
  private readonly goldens: ReadonlyMap<string, { raw: Buffer; scaled: Buffer }>;

  private constructor(manifest: StoryManifest, goldens: ReadonlyMap<string, { raw: Buffer; scaled: Buffer }>) {
    this.manifest = manifest;
    this.goldens = goldens;
    for (const s of manifest.stories)
      this.stories.set(s.name, { ...s, caption: s.caption.replace(/\\(["\\])/g, '$1') });
  }

  /** Reads and scales every golden of the manifest (decoding is asynchronous in the PNG library); `repo` is the repository root the golden paths start at. */
  static async load(manifest: StoryManifest, repo: string): Promise<StoryImages> {
    const goldens = new Map<string, { raw: Buffer; scaled: Buffer }>();
    for (const rel of manifest.stories.flatMap((s) => Object.values(s.golden))) {
      const raw = readFileSync(path.join(repo, rel));
      goldens.set(rel, { raw, scaled: await scalePng(raw, SCALE) });
    }
    return new StoryImages(manifest, goldens);
  }

  /** The story called `name`; an unknown name is an error (a comment names a story that does not exist). */
  story(name: string): StoryEntry {
    const s = this.stories.get(name);
    if (!s) throw new Error(`@image names the story "${name}", which the story manifest does not have`);
    return s;
  }

  /** The stories a header's page shows, by the name rule of `header-stories.ts`. */
  forHeader(headerPath: string): HeaderStories {
    return storiesOfHeader([...this.stories.values()], headerPath);
  }

  /** The images to show for a story, and the scaled PNGs registered as assets: one image when the devices' goldens are byte for byte the same. */
  images(story: StoryEntry): StoryImage[] {
    const devices = this.manifest.devices.map((d) => d.id).filter((id) => story.golden[id] !== undefined);
    const golden = (id: string) => this.goldens.get(story.golden[id] ?? '');
    const first = devices[0];
    if (first === undefined) return [];
    const same = devices.every((id) => golden(id)?.raw.equals(golden(first)?.raw ?? Buffer.alloc(0)));
    const shown = same ? [first] : devices;
    return shown.map((id) => {
      const asset = same ? `assets/${story.name}.png` : `assets/${story.name}-${id}.png`;
      const scaled = golden(id)?.scaled;
      if (scaled) this.used.set(asset, scaled);
      return { asset, devices: same ? devices : [id] };
    });
  }

  /** The scaled assets of every story shown so far, by path under the output folder. */
  assets(): Map<string, Buffer> {
    return this.used;
  }
}
