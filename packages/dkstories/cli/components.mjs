// The catalogue of the stories, derived from the tree (packages/dkstories/README.md "Sections"): the public components are the headers of
// sdk/include/dk/ui/<tier>/, the story sources are the .c files of sdk/stories, and a story's section and component come from its name and its file.
// One implementation: the preview server and tools/nx/check-stories.mjs both read it.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/**
 * The sections of the catalogue, in order: Foundation (the glyph sheets, generated from the set and not stories: serve.mjs, and the text specimens, the story file text.c), the tiers of
 * dk/ui that have public components, the Contexts gallery (generated pages: sdk/stories/host/contexts.c) and the Scenarios (user flows, none yet). A story is a static snapshot; a scenario
 * is a flow.
 */
export const SECTIONS = ['foundation', 'widgets', 'components', 'layout', 'contexts', 'scenarios'];
/** The Foundation subsections that are not stories: the glyph sheets come first. */
export const FOUNDATION_SHEETS = 'glyphs';
/** The tiers whose headers are components (metrics are numbers, stock is drawn by the firmware). */
export const COMPONENT_TIERS = ['widgets', 'components', 'layout'];

/** A story declaration in a source: `{"name", draw, contract, "desc"}` with an optional fifth element, the canvas (`DK_STORY_SCREEN`); group 1 is the name, group 2 the contract (a component name) or 0, group 3 the caption, group 4 the canvas or undefined. */
export const STORY_DECL =
  /\{\s*"([a-z0-9-]+)"\s*,\s*\w+\s*,\s*(?:"([a-z0-9_-]+)"|0)\s*,\s*"((?:[^"\\]|\\.)*)"\s*(?:,\s*(\w+)\s*)?\}/g;

/** The name of a component's one clean story: `<component>-showcase` (sdk/stories/story.h). */
export const SHOWCASE_SUFFIX = '-showcase';

/** The public components of `tiers`: Map name -> {tier, header}, and the header names that break the naming rule (lower case with underscores). */
export function discoverComponents(repo, tiers = COMPONENT_TIERS) {
  const components = new Map();
  const problems = [];
  for (const tier of tiers) {
    const dir = join(repo, 'sdk/include/dk/ui', tier);
    if (!existsSync(dir)) continue;
    for (const f of readdirSync(dir).toSorted())
      if (f.endsWith('.h')) {
        const header = `sdk/include/dk/ui/${tier}/${f}`;
        if (!/^[a-z][a-z0-9]*(_[a-z0-9]+)*\.h$/.test(f))
          problems.push(`${header}: a public header name is lower case with underscores (title_bar.h), no hyphen`);
        components.set(f.slice(0, -2), { tier, header });
      }
  }
  return { components, problems };
}

/** The story sources, paths relative to the repository (sdk/stories/**.c, goldens and the host-only gallery in sdk/stories/host excluded), sorted. */
export function storySources(repo) {
  const found = [];
  const walk = (rel) => {
    for (const e of readdirSync(join(repo, rel), { withFileTypes: true })) {
      if (e.isDirectory() && e.name !== 'golden' && e.name !== 'host') walk(`${rel}/${e.name}`);
      else if (e.isFile() && e.name.endsWith('.c')) found.push(`${rel}/${e.name}`);
    }
  };
  walk('sdk/stories');
  return found.toSorted();
}

/** Every story declaration of the sources: [{name, contract, desc, screen, file}]. */
export function declaredStories(repo, sources = storySources(repo)) {
  return sources.flatMap((file) =>
    [...readFileSync(join(repo, file), 'utf8').matchAll(STORY_DECL)].map((/** @type {(string | undefined)[]} */ m) => ({
      name: m[1],
      contract: m[2] ?? null,
      desc: m[3],
      screen: m[4] === 'DK_STORY_SCREEN',
      file,
    })),
  );
}

/**
 * The section and component of a story. The component is the story name's leading component (names start with the header's base name, hyphens for
 * underscores: `title-bar-long` is `title_bar`), the section its tier folder. A story that names no header (glyph-*, text-*, widgets-all) takes both
 * from its source: sdk/stories/<tier>/<component>.c, or sdk/stories/<section>.c.
 */
export function classify(name, file, components) {
  const page = /^contexts-(.+)-\d+$/.exec(name); // a page of the Contexts gallery (contexts-<context>-<n>): no source file declares it
  if (page) return { section: 'contexts', component: page[1] };
  let best;
  for (const [c, { tier }] of components) {
    const h = c.replace(/_/g, '-');
    if ((name === h || name.startsWith(`${h}-`)) && (!best || h.length > best.h.length)) best = { h, c, tier };
  }
  if (best) return { section: best.tier, component: best.c };
  const parts = file
    .replace(/^sdk\/stories\//, '')
    .replace(/\.c$/, '')
    .split('/');
  return parts.length === 1
    ? { section: parts[0] === 'text' ? 'foundation' : parts[0], component: parts[0] }
    : { section: parts[0], component: parts.slice(1).join('/') };
}
