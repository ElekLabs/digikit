/** One story of the manifest that `packages/dkstories` writes (dist/stories/manifest.json): the facts the docs need. */
export interface StoryEntry {
  name: string;
  /** The component (the header's base name: `title_bar`) and its tier folder (`widgets`, `components`, `layout`). */
  component: string;
  section: string;
  caption: string;
  /** The story that also runs on the device. */
  contract: boolean;
  showcase: boolean;
  canvas: 'page' | 'screen';
  /** Device id to the golden image's path from the repository root, for the devices that have one. */
  golden: Record<string, string>;
}

/** A part of a screen, in pixels from its top left. */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The manifest: the devices (the first is the default; `page` is the box a `page` story draws in) and the stories. */
export interface StoryManifest {
  devices: { id: string; width: number; height: number; page: Box }[];
  stories: StoryEntry[];
}
