// Check (a command of `patchkit:repo-check`): every public component of the SDK has one contract story (widgets and components) and one showcase story (also the layout tier), every story has a
// caption, and the generated font data files are current.
// The components are read from the headers (each sdk/include/dk/ui/{widgets,components}/<name>.h); a contract story is marked in its declaration in sdk/stories/**/*.c.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  SHOWCASE_SUFFIX,
  declaredStories,
  discoverComponents,
  storySources,
} from '../../packages/dkstories/cli/components.mjs';
import { fontFilesOf, nodeSource } from '../../packages/dkglyph/src/index.ts';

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

// The story files are listed by hand in places that cannot glob: index.c (one list function per file and per section), <tier>/contracts.c (one per contract file of the tier) and the module.toml of each
// device viewer section. The viewer has one module per section (the tier of a contract file: `widgets`, `components`), built from the one viewer source: tests/fixtures/modules/design-stories-<tier>/
// holds its module.toml (the section's contract files, its contracts.c, the runner and gather.c) and its section.c (the section's list and its glyph rows). Whether a story is marked in the right file is
// the ast-grep rules' business (stories-contract-*), not repeated here.
const index = readFileSync(join(repo, 'sdk/stories/index.c'), 'utf8');
const isContract = (f) => f.endsWith('.contract.c');
const contractFiles = sources.filter(isContract);
for (const [name, { tier, header }] of components) {
  const file = `sdk/stories/${tier}/${name}.contract.c`;
  if (!contractFiles.includes(file))
    problems.push(`${header}: component "${name}" has no ${file}: its one contract story stands there`);
}
for (const f of contractFiles) {
  const name = f
    .split('/')
    .pop()
    .replace(/\.contract\.c$/, '');
  if (!components.has(name) || components.get(name).tier !== f.split('/')[2])
    problems.push(`${f}: no public component ${name} in dk/ui/${f.split('/')[2]}`);
}
const viewerDir = 'tests/fixtures/modules/design-stories'; // the shared viewer source; each section is the module next to it, design-stories-<tier>
const sections = [...new Set(contractFiles.map((f) => f.split('/')[2]))].toSorted();
const sectionGlyphs = (tier) => {
  const used = new Set();
  for (const f of contractFiles.filter((c) => c.split('/')[2] === tier))
    for (const m of readFileSync(join(repo, f), 'utf8').matchAll(/"([a-z0-9]+\/[a-z0-9-]+)"/g)) used.add(m[1]);
  return used;
};
for (const tier of sections) {
  const toml = `${viewerDir}-${tier}/module.toml`;
  const section = `${viewerDir}-${tier}/section.c`;
  if (!existsSync(join(repo, toml)) || !existsSync(join(repo, section))) {
    problems.push(
      `${viewerDir}-${tier}: the section ${tier} has contract stories but no viewer module (module.toml and section.c)`,
    );
    continue;
  }
  const text = readFileSync(join(repo, toml), 'utf8');
  if (!text.includes(`id = "test/design-stories-${tier}"`))
    problems.push(`${toml}: the id is test/design-stories-${tier}`);
  const listed = new Set([...text.matchAll(/"(?:\.\.\/){4}(sdk\/stories\/[^"]+\.c)"/g)].map((m) => m[1]));
  const required = new Set([
    ...contractFiles.filter((c) => c.split('/')[2] === tier),
    'sdk/stories/run.c',
    'sdk/stories/gather.c',
    `sdk/stories/${tier}/contracts.c`,
    // the shared fixture, for a section whose contract stories use it (sdk/stories/stories.h)
    ...(contractFiles
      .filter((c) => c.split('/')[2] === tier)
      .some((c) => readFileSync(join(repo, c), 'utf8').includes('dk_story_waveform_'))
      ? ['sdk/stories/waveform_fixture.c']
      : []),
  ]);
  for (const f of required) if (!listed.has(f)) problems.push(`${toml}: sources lack ${f}`);
  for (const f of listed)
    if (!required.has(f))
      problems.push(
        `${toml}: lists ${f}, which this section does not compile (its contract files, its contracts.c, run.c, gather.c and the shared fixture it uses only)`,
      );
  const contractsC = readFileSync(join(repo, `sdk/stories/${tier}/contracts.c`), 'utf8');
  for (const f of contractFiles.filter((c) => c.split('/')[2] === tier))
    for (const m of readFileSync(join(repo, f), 'utf8').matchAll(/^const dk_story \*(dk_stories_\w+)\(/gm))
      if (!contractsC.includes(`${m[1]},`))
        problems.push(`sdk/stories/${tier}/contracts.c: the list ${m[1]} of ${f} is not in lists[]`);
  if (!index.includes(`dk_stories_${tier}_contracts,`))
    problems.push(`sdk/stories/index.c: lists[] lacks dk_stories_${tier}_contracts`);

  // The glyphs the section's contract stories draw: the viewer can resolve only the ids its section.c spells (a module links the glyphs its sources name), so every glyph id spelled in a contract
  // story of the section (a literal like "widget/knob") must be a row of its table, with its generated C name, and a row no story of the section draws is dropped.
  const rows = new Map(
    [...readFileSync(join(repo, section), 'utf8').matchAll(/\{"([a-z0-9]+\/[a-z0-9-]+)",\s*&(\w+)\}/g)].map((m) => [
      m[1],
      m[2],
    ]),
  );
  const used = sectionGlyphs(tier);
  for (const [id, name] of rows)
    if (name !== `dk_glyph_${id.replace(/[^a-z0-9]/g, '_')}`)
      problems.push(`${section}: the row "${id}" names ${name}, not its generated C name`);
  for (const id of rows.keys())
    if (!used.has(id))
      problems.push(
        `${section}: the row "${id}" is drawn by no contract story of ${tier}: drop it (the viewer links only the glyphs it spells)`,
      );
  for (const id of used)
    if (!rows.has(id))
      problems.push(
        `${section}: a story draws the glyph "${id}": add {"${id}", &dk_glyph_${id.replace(/[^a-z0-9]/g, '_')}} to dk_story_glyph_list, or the device cannot draw it`,
      );
}
for (const f of sources) {
  if (f.endsWith('/index.c') || f.endsWith('/contracts.c') || isContract(f)) continue;
  for (const m of readFileSync(join(repo, f), 'utf8').matchAll(/^const dk_story \*(dk_stories_\w+)\(/gm))
    if (!index.includes(`${m[1]},`)) problems.push(`sdk/stories/index.c: the list ${m[1]} of ${f} is not in lists[]`);
}

const fontDir = 'sdk/include/dk/ui/metrics';
const fresh = await fontFilesOf(nodeSource, join(repo, 'sdk/design'));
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
