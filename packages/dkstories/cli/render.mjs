// Renders the stories through the `dk-stories` binary (src/main.rs): the one path `check`, `update` and the preview use.
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { fontMetricsOf, glyphJsonOf, nodeSource } from '../../dkglyph/src/index.ts';
import { loadDevices } from '../../devices/src/node.ts';

export const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
/* mappings-look prototype: a filtered preview renders into a folder of its own (out/ is shared by all lanes). */
export const out = process.env.DK_STORIES_OUT ?? path.join(root, 'out/stories');
export const golden = path.join(root, 'sdk/stories/golden');

/** The devices of devices/*.toml with a [screen], or those named by `only` (an error text when it names none). */
export function screenDevices(only) {
  const devices = loadDevices().devices.filter((d) => d.screen && (!only || d.id === only));
  return only && devices.length === 0 ? `device ${only} has no [screen] in devices/*.toml` : devices;
}

/**
 * Renders (command `run`) or accepts (`update`) the stories into out/stories; resolves with the exit status of the renderer: 0 all pass,
 * 1 a difference (the images and manifest.json are still written), 2 a failure. The renderer's output goes to `stdio`.
 */
export async function renderStories(command, { device, story } = {}, stdio = 'inherit') {
  const devices = screenDevices(device);
  if (typeof devices === 'string') throw new Error(devices);
  mkdirSync(out, { recursive: true });
  const glyphs = path.join(out, 'glyphs.json');
  const font = path.join(out, 'font.json');
  writeFileSync(glyphs, JSON.stringify(await glyphJsonOf(nodeSource, path.join(root, 'sdk/design'))));
  writeFileSync(font, JSON.stringify(await fontMetricsOf(nodeSource, path.join(root, 'sdk/design'))));
  const args = [
    'tools/nx/rust-env.mjs',
    '--',
    'cargo',
    'run',
    '--quiet',
    '-p',
    'dkstories',
    '--bin',
    'dk-stories',
    '--',
    command,
    '--glyphs',
    glyphs,
    '--font',
    font,
    '--golden',
    golden,
    '--out',
    out,
    ...devices.flatMap((d) => ['--device', `${d.id}:${d.screen.width}x${d.screen.height}`]),
    ...(story ? ['--story', story] : []),
  ];
  return new Promise((resolve) => {
    spawn('node', args, { cwd: root, stdio }).on('close', (code) => resolve(code ?? 2));
  });
}
