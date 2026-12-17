// The manifest of the stories as data (packages/dkstories/README.md "Manifest"): the facts other tools (the SDK docs) need about each story, derived from the tree
// with the same discovery the preview uses (components.mjs) and the committed goldens. It renders nothing.
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { SHOWCASE_SUFFIX, classify, COMPONENT_TIERS, declaredStories, discoverComponents } from './components.mjs';
import { root, screenDevices } from './render.mjs';

/** Where `manifest` writes the manifest, relative to the repository root (dist/ belongs to each lane). */
export const STORIES_MANIFEST = 'dist/stories/manifest.json';

/**
 * The manifest: `devices` (id, screen size; the first is the default device), and per declared story its `name`, `component` and `section`, `caption`
 * (the story's one-line desc), `contract` (runs on the device), `showcase`, `canvas` (`page`, or `screen` for a story drawn on the whole screen) and `golden`
 * (device id -> path of the golden image from the repository root, for the devices that have one).
 */
export function storyManifest() {
  const devices = screenDevices();
  const { components } = discoverComponents(root, COMPONENT_TIERS);
  const stories = declaredStories(root).map((s) => {
    const { section, component } = classify(s.name, s.file, components);
    const goldens = Object.fromEntries(
      devices
        .map((d) => [d.id, path.join('sdk/stories/golden', d.id, `${s.name}.png`)])
        .filter(([, rel]) => existsSync(path.join(root, rel))),
    );
    return {
      name: s.name,
      component,
      section,
      caption: s.desc,
      contract: s.contract !== null,
      showcase: s.name.endsWith(SHOWCASE_SUFFIX),
      canvas: s.screen ? 'screen' : 'page',
      golden: goldens,
    };
  });
  return {
    devices: devices.map((d) => ({ id: d.id, width: d.screen.width, height: d.screen.height })),
    stories,
  };
}

/** Writes the manifest to `STORIES_MANIFEST`; returns its path. */
export function writeManifest() {
  const file = path.join(root, STORIES_MANIFEST);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, `${JSON.stringify(storyManifest(), null, 1)}\n`);
  return file;
}
