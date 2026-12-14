// Check (a command of `patchkit:repo-check`): every public component of the SDK has a contract story, and the generated font metrics header is current.
// The components are read from the headers (each sdk/include/dk/ui/{widgets,components}/<name>.h); a contract story is marked in its declaration in sdk/stories/*.c.
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = fileURLToPath(new URL('../../', import.meta.url));
const problems = [];

// The public components, from the headers: each header dk/ui/<tier>/<name>.h of the tiers widgets and components (the component is its file name). The metrics are
// numbers, the layout is geometry (tested in sdk/tests/ui/layout.c) and the stock tier is drawn by the firmware: none of them has a story of its own.
// The parameter row has no story yet (it was outside the checked headers before the tiers): a debt, listed here until its story is added.
const noStoryYet = new Set(['param_row']);
const components = new Map(); // name -> header
for (const tier of ['widgets', 'components']) {
  const dir = join(repo, 'sdk/include/dk/ui', tier);
  if (!existsSync(dir)) continue;
  for (const f of readdirSync(dir))
    if (f.endsWith('.h')) {
      // a header is lower-case words joined with underscores (title_bar.h), as in the rest of the SDK; the component is its base name
      if (!/^[a-z][a-z0-9]*(_[a-z0-9]+)*\.h$/.test(f))
        problems.push(
          `sdk/include/dk/ui/${tier}/${f}: a public header name is lower case with underscores (title_bar.h), no hyphen`,
        );
      if (!noStoryYet.has(f.slice(0, -2))) components.set(f.slice(0, -2), `sdk/include/dk/ui/${tier}/${f}`);
    }
}

// The contract marks: the third field of a story declaration, `{"name", draw, "component"}` (sdk/stories/story.h).
const marked = new Set();
const sources = readdirSync(join(repo, 'sdk/stories')).filter((f) => f.endsWith('.c'));
for (const f of sources)
  for (const m of readFileSync(join(repo, 'sdk/stories', f), 'utf8').matchAll(
    /\{\s*"[a-z0-9-]+"\s*,\s*\w+\s*,\s*"([a-z0-9_-]+)"\s*\}/g,
  )) {
    if (components.has(m[1])) marked.add(m[1]);
    else
      problems.push(
        `sdk/stories/${f}: a story is the contract story of "${m[1]}", which is no public component (dk/ui/{widgets,components}/<name>.h)`,
      );
  }
for (const [name, header] of components)
  if (!marked.has(name))
    problems.push(
      `${header}: component "${name}" has no contract story: mark one in sdk/stories as {"<story>", <draw>, "${name}"}`,
    );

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
  for (const m of readFileSync(join(repo, 'sdk/stories', f), 'utf8').matchAll(/"([a-z0-9]+\/[a-z0-9-]+)"/g))
    used.add(m[1]);
for (const id of used)
  if (!rows.has(id))
    problems.push(
      `${viewer}: a story draws the glyph "${id}": add {"${id}", &dk_glyph_${id.replace(/[^a-z0-9]/g, '_')}} to dk_story_glyph, or the device cannot draw it`,
    );

const font = 'sdk/include/dk/ui/metrics/font_metrics.h';
const fresh = execFileSync('node', ['packages/dkglyph/cli/glyphs.mjs', 'font', 'header'], {
  cwd: repo,
  encoding: 'utf8',
});
if (fresh !== readFileSync(join(repo, font), 'utf8')) problems.push(`${font} is stale: run mise run glyphs:font`);

if (problems.length) {
  for (const p of problems) console.error(`check-stories: ${p}`);
  process.exit(1);
}
console.log(
  `check-stories: ${components.size} public component(s) have a contract story, the font metrics header is current`,
);
