// Check (a command of `patchkit:repo-check`): every public component of the SDK has one contract story (widgets and components) and one showcase story (also the layout tier), every story has a
// caption, and the generated font data files are current.
// The components are read from the headers (each sdk/include/dk/ui/{widgets,components}/<name>.h); a contract story is marked in its declaration in sdk/stories/**/*.c.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  SHOWCASE_SUFFIX,
  declaredStories,
  discoverComponents,
  storySources,
} from '../../packages/dkstories/cli/components.mjs';

const repo = fileURLToPath(new URL('../../', import.meta.url));
const problems = [];

// The public components, from the headers (sdk/include/dk/ui/{widgets,components}/<name>.h; the component is its file name). The metrics are numbers, the layout
// is geometry (tested in sdk/tests/ui/layout.c; its stories draw the boxes) and the stock tier is drawn by the firmware. One discovery with the preview.
const { components, problems: headerProblems } = discoverComponents(repo, ['widgets', 'components']);
problems.push(...headerProblems);

// The showcase stories: each component of the three tiers has exactly one, `<component>-showcase` (sdk/stories/story.h); the layout tier is geometry and has no contract story.
const { components: layoutComponents } = discoverComponents(repo, ['layout']);
const declared = declaredStories(repo);
for (const [name, { header }] of [...components, ...layoutComponents]) {
  const showcase = `${name.replace(/_/g, '-')}${SHOWCASE_SUFFIX}`;
  const count = declared.filter((s) => s.name === showcase).length;
  if (count !== 1)
    problems.push(
      `${header}: component "${name}" has ${count} stories named ${showcase}, it needs exactly one (its clean story: typical use, centred through the layout tier)`,
    );
}
for (const s of declared) {
  if (!s.desc.trim()) problems.push(`${s.file}: story ${s.name} has an empty caption (the fourth field)`);
  if (
    s.name.endsWith(SHOWCASE_SUFFIX) &&
    ![...components, ...layoutComponents].some(([n]) => s.name === `${n.replace(/_/g, '-')}${SHOWCASE_SUFFIX}`)
  )
    problems.push(`${s.file}: ${s.name} is a showcase of no public component`);
}

// The contract marks: the third field of a story declaration, `{"name", draw, "component"}` (sdk/stories/story.h).
const marked = new Map();
const sources = storySources(repo);
for (const s of declared) {
  if (!s.contract) continue;
  if (components.has(s.contract)) marked.set(s.contract, [...(marked.get(s.contract) ?? []), s.name]);
  else
    problems.push(
      `${s.file}: a story is the contract story of "${s.contract}", which is no public component (dk/ui/{widgets,components}/<name>.h)`,
    );
}
for (const [name, { header }] of components) {
  const names = marked.get(name) ?? [];
  if (names.length === 0)
    problems.push(
      `${header}: component "${name}" has no contract story: mark one in sdk/stories as {"<story>", <draw>, "${name}", "<caption>"}`,
    );
  else if (names.length > 1)
    problems.push(
      `${header}: component "${name}" has ${names.length} contract stories (${names.join(', ')}), it needs exactly one`,
    );
}

// The story files are listed by hand in two places that cannot glob: index.c (one list function per file) and the module.toml of the device viewer.
const index = readFileSync(join(repo, 'sdk/stories/index.c'), 'utf8');
const viewerToml = readFileSync(join(repo, 'tests/fixtures/modules/design-stories/module.toml'), 'utf8');
const listed = new Set(
  [...viewerToml.matchAll(/"\.\.\/\.\.\/\.\.\/\.\.\/(sdk\/stories\/[^"]+\.c)"/g)].map((m) => m[1]),
);
for (const f of sources) {
  if (f.endsWith('/index.c')) continue;
  if (!listed.has(f)) problems.push(`tests/fixtures/modules/design-stories/module.toml: sources lack ${f}`);
  for (const m of readFileSync(join(repo, f), 'utf8').matchAll(/^const dk_story \*(dk_stories_\w+)\(/gm))
    if (!index.includes(`${m[1]},`)) problems.push(`sdk/stories/index.c: the list ${m[1]} of ${f} is not in lists[]`);
}
for (const f of listed)
  if (!sources.includes(f))
    problems.push(`tests/fixtures/modules/design-stories/module.toml: lists ${f}, which is no story source`);

// The glyphs the stories draw: the device viewer can resolve only the ids its own table spells (a module links the glyphs its sources name), so every glyph id
// spelled in a story (a literal like "widget/knob") must be a row of the table of tests/fixtures/modules/design-stories, with its generated C name.
const viewer = 'tests/fixtures/modules/design-stories/src/design_stories.c';
const rows = new Map(
  [...readFileSync(join(repo, viewer), 'utf8').matchAll(/\{"([a-z0-9]+\/[a-z0-9-]+)",\s*&(\w+)\}/g)].map((m) => [
    m[1],
    m[2],
  ]),
);
for (const [id, name] of rows)
  if (name !== `dk_glyph_${id.replace(/[^a-z0-9]/g, '_')}`)
    problems.push(`${viewer}: the row "${id}" names ${name}, not its generated C name`);
const used = new Set();
for (const f of sources)
  for (const m of readFileSync(join(repo, f), 'utf8').matchAll(/"([a-z0-9]+\/[a-z0-9-]+)"/g)) used.add(m[1]);
for (const id of used)
  if (!rows.has(id))
    problems.push(
      `${viewer}: a story draws the glyph "${id}": add {"${id}", &dk_glyph_${id.replace(/[^a-z0-9]/g, '_')}} to dk_story_glyph, or the device cannot draw it`,
    );

const fontDir = 'sdk/include/dk/ui/metrics';
const fresh = JSON.parse(
  execFileSync('node', ['packages/dkglyph/cli/glyphs.mjs', 'font', 'files'], { cwd: repo, encoding: 'utf8' }),
);
for (const [file, text] of Object.entries(fresh))
  if (!existsSync(join(repo, fontDir, file)) || text !== readFileSync(join(repo, fontDir, file), 'utf8'))
    problems.push(`${fontDir}/${file} is stale: run mise run glyphs:font`);

if (problems.length) {
  for (const p of problems) console.error(`check-stories: ${p}`);
  process.exit(1);
}
console.log(
  `check-stories: ${components.size} public component(s) have a contract story, every component has a showcase, the font data files are current`,
);
