#!/usr/bin/env node
// SDK documentation from the public headers (sdk/include/dk/**/*.h): Markdown per header with indexes and cross-links, llms.txt and llms-full.txt.
//
//     node packages/sdkdocs/cli/sdkdocs.mjs [--include DIR] [--out DIR]   write the pages (default sdk/include -> dist/sdk-docs; --out must be inside out/ or dist/)
//     node packages/sdkdocs/cli/sdkdocs.mjs --check [--include DIR]       list undocumented symbols, @param mismatches, texts that break a writing rule, parse errors and what is skipped; exit 1 on mismatches, text faults, parse errors or a missing doc in an enforced header (ENFORCED_DOC_PATHS)
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
// StoryImages is not in the index: the site imports the index, and the image library is native
import { StoryImages } from '../src/story-images.ts';
import { STORIES_MANIFEST } from '../../dkstories/cli/manifest.mjs';
import {
  SDK_DOCS_DIR,
  checkDocs,
  checkLinks,
  enforcedMissing,
  createCParser,
  readHeaders,
  renderSite,
  replaceFolder,
} from '../src/index.ts';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const args = process.argv.slice(2);
const fail = (message) => {
  console.error(`sdkdocs: ${message}`);
  process.exit(2);
};
const flag = (name, fallback) => {
  const i = args.indexOf(name);
  if (i < 0) return fallback;
  const value = args[i + 1];
  if (!value || value.startsWith('--')) fail(`${name} needs a value`);
  return path.resolve(value);
};
const check = args.includes('--check');
const includeRoot = flag('--include', path.join(root, 'sdk/include'));
const outDir = flag('--out', path.join(root, SDK_DOCS_DIR));

// The tool replaces its output folder, so that folder must be a generated one: a subfolder of out/ or dist/.
const under = (dir, parent) => {
  const rel = path.relative(parent, dir);
  return rel !== '' && !rel.startsWith('..') && !path.isAbsolute(rel);
};
if (!check && !under(outDir, path.join(root, 'out')) && !under(outDir, path.join(root, 'dist'))) {
  fail(`--out ${outDir} must be a folder inside out/ or dist/ of the repository`);
}

const headers = readHeaders(await createCParser(), includeRoot);
const report = checkDocs(headers);
const skippedText = `skipped: ${report.skipped.macros} macros, ${report.skipped.data} data declarations, ${report.skipped.alternatives} #else/#elif branches, ${report.skipped.bodyConditionals} #if blocks in struct/enum bodies`;
const errors = headers.reduce((n, h) => n + h.parseErrors, 0);

if (check) {
  for (const m of report.missing) console.log(`missing doc: ${m.header}:${m.line} ${m.kind} ${m.name}`);
  for (const m of report.mismatches) {
    console.log(
      `@param mismatch: ${m.header}:${m.line} ${m.symbol}: "${m.param}" is not one of (${m.actual.join(', ')})`,
    );
  }
  for (const f of report.faults) console.log(`text: ${f.header}:${f.line} ${f.name}: ${f.fault}`);
  for (const h of headers) if (h.parseErrors > 0) console.log(`parse errors: ${h.path}: ${h.parseErrors}`);
  const enforced = enforcedMissing(report);
  console.log(
    `${report.symbols} symbols, ${report.documented} documented, ${report.missing.length} missing (${enforced.length} in enforced headers), ${report.mismatches.length} @param mismatches, ${report.faults.length} text faults, ${errors} parse errors; ${skippedText}`,
  );
  const failed = report.mismatches.length > 0 || report.faults.length > 0 || errors > 0 || enforced.length > 0;
  process.exit(failed ? 1 : 0);
}

// The story manifest (the @digi/dkstories:manifest target) gives the screenshots; without it the pages have none.
const manifestFile = path.join(root, STORIES_MANIFEST);
if (!existsSync(manifestFile))
  fail(`${STORIES_MANIFEST} is missing: run \`node packages/dkstories/cli/stories.mjs manifest\``);
const stories = await StoryImages.load(JSON.parse(readFileSync(manifestFile, 'utf8')), root);
const site = renderSite(
  headers,
  'digikit SDK',
  'C headers of the digikit module SDK: the calls, types and constants a module uses.',
  stories,
);
// The pages are written and checked beside the output folder and move there only when the check passes.
let broken = [];
const written = await replaceFolder(outDir, async (dir) => {
  for (const [rel, content] of [...site.files, ...site.assets]) {
    const file = path.join(dir, rel);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  // Every relative link must reach a page and, with a #, a heading of it (remark-validate-links through unified-engine).
  broken = await checkLinks(dir);
  return broken.length === 0;
});
for (const b of broken) console.log(`broken link: ${b.file}: ${b.message}`);
console.log(
  `${headers.length} pages, ${site.files.size} files, ${site.assets.size} images, ${site.links} cross-links, ${broken.length} broken links, ${report.symbols} symbols (${report.documented} documented, ${report.missing.length} without docs), ${report.mismatches.length} @param mismatches, ${errors} parse errors; ${skippedText} -> ${written ? path.relative(root, outDir) : 'not written'}`,
);
process.exit(written ? 0 : 1);
