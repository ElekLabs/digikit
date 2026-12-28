#!/usr/bin/env node
// Stories of the SDK components (packages/dkstories/README.md).
//
//     node packages/dkstories/cli/stories.mjs [dev] [--no-open] [--port N]       live preview of the stories (no build of the site); reloads when a story, a component header or a golden changes
//     node packages/dkstories/cli/stories.mjs check [--device ID] [--story NAME]   render, compare with the goldens, write actual and diff images to out/stories; exit 1 on a difference
//     node packages/dkstories/cli/stories.mjs manifest                              write dist/stories/manifest.json: the stories' facts as data (no render)
//     node packages/dkstories/cli/stories.mjs update [--device ID] [--story NAME]  render and write the goldens (sdk/stories/golden/<device>/<story>.png)
import { fileURLToPath } from 'node:url';

const usage =
  'usage: stories.mjs [dev] [--no-open] [--port N] [--only PREFIX] | manifest | check|update [--device ID] [--story NAME]';

function fail(message) {
  console.error(`error: ${message}\n${usage}`);
  process.exit(2);
}

/** @type {(string | undefined)[]} */
const given = process.argv.slice(2); // an index past the end reads undefined
const [first, ...rest] = given;
const command = first === undefined || first.startsWith('-') ? 'dev' : first;
const args = command === 'dev' && first?.startsWith('-') ? [first, ...rest] : rest;
if (!['dev', 'check', 'update', 'manifest'].includes(command)) fail(`unknown command ${command}`);

const flags = { open: true };
for (let i = 0; i < args.length; i += 1) {
  const a = args[i];
  if (command === 'dev' && a === '--no-open') flags.open = false;
  else if (command === 'dev' && a === '--only') {
    // mappings-look prototype: show only the stories whose name starts with this, and no glyph sheets
    const v = args[++i];
    if (v === undefined) fail('--only needs a name prefix');
    flags.only = v;
    process.env.DK_STORIES_OUT = fileURLToPath(new URL('../../../out/mappings-look/stories', import.meta.url));
  } else if (command === 'dev' && a === '--port') {
    const v = args[++i];
    if (v === undefined || !/^\d+$/.test(v)) fail('--port needs an integer');
    flags.port = Number(v);
  } else if (command !== 'dev' && command !== 'manifest' && (a === '--device' || a === '--story')) {
    if (args[i + 1] === undefined) fail(`${a} needs a value`);
    flags[a.slice(2)] = args[++i];
  } else fail(`unknown option ${a}`);
}

const { renderStories, screenDevices } = await import('./render.mjs');

if (command === 'manifest') {
  const { writeManifest } = await import('./manifest.mjs');
  console.log(`wrote ${writeManifest()}`);
} else if (command === 'dev') {
  const { serve } = await import('./serve.mjs');
  await serve(flags);
} else {
  const devices = screenDevices(flags.device);
  if (typeof devices === 'string') fail(devices);
  process.exit(await renderStories(command === 'check' ? 'run' : 'update', flags));
}
