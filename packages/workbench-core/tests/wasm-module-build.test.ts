// The module build (src/library/wasm/module-build.ts) on fake tools: which tool runs with which arguments in which order, which files it reads and writes,
// and how a failing tool or patchkit call ends. The byte-identity against the native build needs the real toolchain and is a separate check.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { CompileError } from '../src/library/module-compiler.ts';
import type { DkmodInfo } from '../src/library/dkmod-reader.ts';
import { memoryTree, normalize, type BuildTree } from '../src/library/wasm/build-tree.ts';
import { GCC_INCLUDE, LIBGCC, ROOT, buildDkm } from '../src/library/wasm/module-build.ts';
import { SdkObject } from '../src/library/wasm/sdk-object.ts';
import {
  PatchkitFailure,
  ToolFailure,
  type GlyphUses,
  type PatchkitTools,
  type WorkbenchFiles,
  type ToolName,
  type ToolRunner,
} from '../src/library/wasm/tools.ts';

const enc = new TextEncoder();
const dec = new TextDecoder();
const MODDIR = `${ROOT}/modules-in/demo`;

interface Call {
  tool: ToolName;
  args: string[];
}

/** Tools that write the file after `-o` (objcopy: its last argument) and answer `nm` from a table of symbols by file name. */
function fakeTools(tree: BuildTree, symbols: Record<string, string[]> = {}, fail?: (call: Call) => boolean) {
  const calls: Call[] = [];
  const runner: ToolRunner = {
    async run(tool, args) {
      const call = { tool, args };
      calls.push(call);
      if (fail?.(call)) throw new ToolFailure(tool, 1, 'demo.c:1: error: boom');
      if (tool === 'nm') {
        const file = args[args.length - 1]!;
        return (symbols[`${args.slice(0, -1).join(' ')} ${file.slice(file.lastIndexOf('/') + 1)}`] ?? [])
          .map((n) => `00000000 T ${n}`)
          .join('\n');
      }
      const out = tool === 'objcopy' ? args[args.length - 1]! : args[args.indexOf('-o') + 1]!;
      tree.put(out, enc.encode(`${tool}:${args.join(' ')}`));
      return '';
    },
  };
  return { runner, calls };
}

interface PatchkitLog {
  moduleIds: [string, string][];
  sharc: { sources: string[]; includes: Record<string, string> }[];
  cf: string[];
  /** the glyph JSON `glyphFiles` got, parsed */
  glyphJson: { glyphs: { id: string }[] }[];
  pack: {
    manifest: string;
    files: Record<string, string>;
    id: string;
    device: string;
    known: string[];
    workbench?: unknown;
  }[];
}

function fakePatchkit(
  files: Record<string, string>,
  moduleToml: string,
  ids = '',
  workbench: WorkbenchFiles | null = null,
  glyphUses: GlyphUses = { includes: false, names: [] },
): { tools: PatchkitTools; log: PatchkitLog } {
  const log: PatchkitLog = { moduleIds: [], sharc: [], cf: [], glyphJson: [], pack: [] };
  const info: DkmodInfo = {
    id: 'em/demo',
    version: '1.0.0',
    author: 'em',
    type: 'machine',
    page_sha256: null,
    files: [],
    manifest: null,
    module_toml: moduleToml,
  };
  const tools: PatchkitTools = {
    dkmodInfo: () => info,
    dkmodFiles: () => new Map(Object.entries(files).map(([p, t]) => [p, enc.encode(t)])),
    moduleIds(manifest, id) {
      log.moduleIds.push([manifest, id]);
      return ids;
    },
    workbench: () => workbench,
    glyphUses: () => glyphUses,
    glyphFiles(json) {
      log.glyphJson.push(JSON.parse(json));
      return { files: { 'dk_glyphs.h': '/* header */', 'dk_glyphs.c': '/* source */' } };
    },
    sharcObject(input) {
      log.sharc.push(input);
      return `sharc-object(${input.sources.join('+')})`;
    },
    cfObject(elf) {
      log.cf.push(dec.decode(elf));
      return `cf-object(${log.cf.length})`;
    },
    pack(bundle, id, device) {
      const m = bundle.modules[0]!;
      log.pack.push({
        manifest: m.manifest,
        files: m.files,
        id,
        device,
        known: bundle.known,
        ...(m.workbench ? { workbench: m.workbench } : {}),
      });
      return { dkm: enc.encode(`dkm:${id}:${device}`), addrmap: `map:${id}:${device}` };
    },
  };
  return { tools, log };
}

/** The inputs of a build: SDK sources, gcc's headers and libgcc. */
function inputs(tree: BuildTree, sdkFiles = ['a', 'b']) {
  for (const n of sdkFiles) tree.put(`${ROOT}/sdk/src/${n}.c`, enc.encode(`/* ${n} */`));
  tree.put(`${GCC_INCLUDE}/stddef.h`, enc.encode('/* */'));
  tree.put(LIBGCC, enc.encode('ar'));
}

const C_MODULE = `[module]\nid = "em/demo"\n[[object]]\npath = "build/demo.dko.json"\nsources = ["src/module.c"]\n`;

test('a C module compiles, links the SDK members it calls and the libgcc helpers it needs, then packs', async () => {
  const tree = memoryTree();
  inputs(tree);
  const { runner, calls } = fakeTools(tree, {
    '-g --defined-only sdk.o': ['dk_log', 'dk_other'],
    '-u 0_module.o': ['dk_log', 'dk_missing', '__udivdi3'],
    '-u sdk-linked.o': ['__udivdi3'],
    [`-g --defined-only ${LIBGCC.slice(1)}`]: ['__udivdi3', 'not_helper'],
    '-g --defined-only sdk-linked.o': ['dk_log', 'main'],
    '-g --defined-only helpers.o': ['dk_log', 'main', '__udivdi3', '__umoddi3'],
  });
  const { tools, log } = fakePatchkit({ 'module.toml': C_MODULE, 'src/module.c': 'int x;' }, C_MODULE);
  const r = await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });

  const steps = calls.map(
    (c) =>
      c.tool +
      ' ' +
      c.args.filter((a) => !a.startsWith('-I') && !a.startsWith('-f') && !a.startsWith('-W') && a !== '-Os').join(' '),
  );
  assert.deepEqual(steps, [
    `cc1 -quiet -dumpbase module.c -dumpbase-ext .c -mcpu=54418 -std=c11 -isystem ${GCC_INCLUDE} ${MODDIR}/src/module.c -o ${ROOT}/tmp/0_module.s`,
    `as -mcpu=54418 -o ${ROOT}/tmp/0_module.o ${ROOT}/tmp/0_module.s`,
    `cc1 -quiet -dumpbase a.c -dumpbase-ext .c -mcpu=54418 -std=c11 -isystem ${GCC_INCLUDE} ${ROOT}/sdk/src/a.c -o ${ROOT}/tmp/sdk0.s`,
    `as -mcpu=54418 -o ${ROOT}/tmp/sdk0.o ${ROOT}/tmp/sdk0.s`,
    `cc1 -quiet -dumpbase b.c -dumpbase-ext .c -mcpu=54418 -std=c11 -isystem ${GCC_INCLUDE} ${ROOT}/sdk/src/b.c -o ${ROOT}/tmp/sdk1.s`,
    `as -mcpu=54418 -o ${ROOT}/tmp/sdk1.o ${ROOT}/tmp/sdk1.s`,
    `ld -r -o ${ROOT}/tmp/sdk.o ${ROOT}/tmp/sdk0.o ${ROOT}/tmp/sdk1.o`,
    `nm -g --defined-only ${ROOT}/tmp/sdk.o`,
    `nm -u ${ROOT}/tmp/0_module.o`,
    `ld -r --gc-sections -o ${ROOT}/tmp/sdk-part.o -u dk_log ${ROOT}/tmp/sdk.o`,
    `ld -r -o ${ROOT}/tmp/sdk-linked.o ${ROOT}/tmp/0_module.o ${ROOT}/tmp/sdk-part.o`,
    `nm -u ${ROOT}/tmp/sdk-linked.o`,
    `nm -g --defined-only ${LIBGCC}`,
    `nm -g --defined-only ${ROOT}/tmp/sdk-linked.o`,
    `ld -r -o ${ROOT}/tmp/helpers.o ${ROOT}/tmp/sdk-linked.o ${LIBGCC}`,
    `nm -g --defined-only ${ROOT}/tmp/helpers.o`,
    `objcopy --remove-section=.eh_frame --localize-symbol=__udivdi3 --localize-symbol=__umoddi3 ${ROOT}/tmp/helpers.o ${ROOT}/tmp/helpers-local.o`,
  ]);
  // the include folders: the module's own first, then the repository's, in the order of pins.toml
  const first = calls[0]!.args.filter((a) => a.startsWith('-I'));
  assert.deepEqual(first, [
    `-I${MODDIR}/build/gen`,
    `-I${MODDIR}/src`,
    ...[
      'ports/bindings/inc',
      'ports/bindings/include',
      'runtime/core/include',
      'runtime/platform/ui/include',
      'sdk/include',
    ].map((d) => `-I${ROOT}/${d}`),
  ]);
  assert.deepEqual(
    first.slice(2),
    calls[2]!.args.filter((a) => a.startsWith('-I')),
  );
  // patchkit gets the last file of the link, the manifest with the object it made, the id and the device
  assert.equal(log.cf.length, 1);
  assert.match(log.cf[0]!, /^objcopy:/);
  assert.deepEqual(log.pack, [
    { manifest: C_MODULE, files: { 'build/demo.dko.json': 'cf-object(1)' }, id: 'em/demo', device: 'dev-a', known: [] },
  ]);
  assert.equal(dec.decode(r.dkm), 'dkm:em/demo:dev-a');
});

test('a module that calls no SDK function and needs no helper goes from its object straight to patchkit', async () => {
  const tree = memoryTree();
  inputs(tree);
  const { runner, calls } = fakeTools(tree, { '-g --defined-only sdk.o': ['dk_log'] });
  const { tools, log } = fakePatchkit({ 'module.toml': C_MODULE, 'src/module.c': 'int x;' }, C_MODULE);
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-b',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.equal(calls.filter((c) => c.tool === 'objcopy').length, 0);
  assert.equal(calls.filter((c) => c.tool === 'ld' && c.args.includes('--gc-sections')).length, 0);
  // patchkit gets the object of `as`: nothing was linked after it
  assert.equal(log.cf[0], `as:-mcpu=54418 -o ${ROOT}/tmp/0_module.o ${ROOT}/tmp/0_module.s`);
  assert.equal(log.pack[0]!.device, 'dev-b');
});

test('the pack is given the module.toml of the repository modules in the inputs, and not those of the module under build', async () => {
  const tree = memoryTree();
  inputs(tree);
  tree.put(`${ROOT}/runtime/platform/ui/module.toml`, enc.encode('ui'));
  tree.put(`${ROOT}/services/lfo/dks/module.toml`, enc.encode('lfo'));
  tree.put(`${ROOT}/modules/tool/a/module.toml`, enc.encode('tool'));
  tree.put(`${ROOT}/modules-in/other/module.toml`, enc.encode('not a repository module'));
  const { runner } = fakeTools(tree, { '-g --defined-only sdk.o': ['dk_log'] });
  const { tools, log } = fakePatchkit({ 'module.toml': C_MODULE, 'src/module.c': 'int x;' }, C_MODULE);
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.deepEqual(log.pack[0]!.known.toSorted(), ['lfo', 'tool', 'ui']);
});

test('several sources are merged with ld -r; the package files and module_ids.h are in the tree for the compiler', async () => {
  const toml = `[[object]]\npath = "build/demo.dko.json"\nsources = ["src/a.c", "src/b.c"]\n`;
  const tree = memoryTree();
  inputs(tree, []);
  const { runner, calls } = fakeTools(tree);
  const { tools, log } = fakePatchkit({ 'module.toml': toml, 'src/a.c': 'a', 'src/b.c': 'b' }, toml, '#define ID 1\n');
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.deepEqual(log.moduleIds, [[toml, 'em/demo']]);
  assert.equal(dec.decode(tree.get(`${MODDIR}/build/gen/module_ids.h`)), '#define ID 1\n');
  assert.equal(dec.decode(tree.get(`${MODDIR}/src/b.c`)), 'b');
  const merge = calls.find((c) => c.tool === 'ld')!;
  assert.deepEqual(merge.args, ['-r', '-o', `${ROOT}/tmp/all.o`, `${ROOT}/tmp/0_a.o`, `${ROOT}/tmp/1_b.o`]);
});

const WORKBENCH: WorkbenchFiles = {
  files: {
    'workbench_descriptor.h': '/* descriptor */',
    'workbench_queries.h': '/* queries */',
    'workbench_queries.c': 'int q;',
  },
  runtime_floor: 7,
  descriptor: [1, 2],
  sources: ['workbench_queries.c'],
};

test('the generated Workbench files are in build/gen before the C is compiled, the query source is compiled with the first C object, and the pack gets the floor and descriptor', async () => {
  const toml = `[[object]]\npath = "build/dsp.dko.json"\nsources = ["dsp/main.s"]\n[[object]]\npath = "build/demo.dko.json"\nsources = ["src/module.c"]\n[[object]]\npath = "build/other.dko.json"\nsources = ["src/other.c"]\n`;
  const tree = memoryTree();
  inputs(tree, []);
  const { runner, calls } = fakeTools(tree);
  const { tools, log } = fakePatchkit(
    { 'module.toml': toml, 'dsp/main.s': 'main', 'src/module.c': 'int x;', 'src/other.c': 'int y;' },
    toml,
    '',
    WORKBENCH,
  );
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  for (const [name, text] of Object.entries(WORKBENCH.files))
    assert.equal(dec.decode(tree.get(`${MODDIR}/build/gen/${name}`)), text, name);
  const compiled = calls.filter((c) => c.tool === 'cc1').map((c) => c.args[c.args.indexOf('-o') - 1]);
  assert.deepEqual(compiled, [
    `${MODDIR}/src/module.c`,
    `${MODDIR}/build/gen/workbench_queries.c`,
    `${MODDIR}/src/other.c`,
  ]);
  assert.deepEqual(log.pack[0]!.workbench, { runtime_floor: 7, descriptor: [1, 2] });
});

test('a module with no Workbench declaration compiles no query source and gives the pack no part', async () => {
  const tree = memoryTree();
  inputs(tree, []);
  const { runner, calls } = fakeTools(tree);
  const { tools, log } = fakePatchkit({ 'module.toml': C_MODULE, 'src/module.c': 'int x;' }, C_MODULE);
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.equal(calls.filter((c) => c.tool === 'cc1').length, 1);
  assert.equal('workbench' in log.pack[0]!, false);
});

test('a SHARC+ object goes to patchkit as texts, with the include files of the module, its own folder and the SDK, the first folder winning', async () => {
  const toml = `[[object]]\npath = "build/dsp.dko.json"\nsources = ["dsp/main.s"]\n[[object]]\npath = "build/payload.hex"\nsources = []\n`;
  const tree = memoryTree();
  inputs(tree, []);
  tree.put(`${ROOT}/sdk/dsp/contract/shared.inc`, enc.encode('sdk shared'));
  tree.put(`${ROOT}/sdk/dsp/contract/only-sdk.inc`, enc.encode('sdk only'));
  const { runner, calls } = fakeTools(tree);
  const { tools, log } = fakePatchkit(
    {
      'module.toml': toml,
      'dsp/main.s': 'main',
      'dsp/local.inc': 'local',
      'src/shared.inc': 'module shared',
      'build/payload.hex': 'DEADBEEF',
    },
    toml,
  );
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.equal(calls.length, 0, 'no ColdFire tool runs for a SHARC+ source');
  assert.deepEqual(log.sharc[0]!.sources, ['main']);
  assert.equal(log.sharc[0]!.includes['shared.inc'], 'module shared');
  assert.equal(log.sharc[0]!.includes['only-sdk.inc'], 'sdk only');
  assert.equal(log.sharc[0]!.includes['local.inc'], 'local');
  assert.deepEqual(log.pack[0]!.files, { 'build/dsp.dko.json': 'sharc-object(main)', 'build/payload.hex': 'DEADBEEF' });
});

test('a failing tool or patchkit call is a CompileError with the tool text; another error is not turned into one', async () => {
  const tree = memoryTree();
  inputs(tree);
  const files = { 'module.toml': C_MODULE, 'src/module.c': 'int x;' };
  const { runner } = fakeTools(tree, {}, (c) => c.tool === 'cc1');
  await assert.rejects(
    buildDkm({
      dkmod: new Uint8Array(1),
      device: 'dev-a',
      tools: runner,
      patchkit: fakePatchkit(files, C_MODULE).tools,
      tree,
      sdk: new SdkObject(),
    }),
    (e: unknown) => e instanceof CompileError && e.message.includes('cc1 failed (1):\ndemo.c:1: error: boom'),
  );

  const bad = fakePatchkit(files, C_MODULE).tools;
  bad.pack = () => {
    throw new PatchkitFailure('pk_pack', 'no machine page');
  };
  await assert.rejects(
    buildDkm({
      dkmod: new Uint8Array(1),
      device: 'dev-a',
      tools: fakeTools(tree).runner,
      patchkit: bad,
      tree,
      sdk: new SdkObject(),
    }),
    (e: unknown) => e instanceof CompileError && e.message === 'pk_pack: no machine page',
  );

  const broken = fakePatchkit(files, C_MODULE).tools;
  broken.dkmodFiles = () => {
    throw new Error('out of memory');
  };
  await assert.rejects(
    buildDkm({
      dkmod: new Uint8Array(1),
      device: 'dev-a',
      tools: fakeTools(tree).runner,
      patchkit: broken,
      tree,
      sdk: new SdkObject(),
    }),
    (e: unknown) => e instanceof Error && !(e instanceof CompileError) && e.message === 'out of memory',
  );
});

test('the committed id list of the package goes to patchkit beside the objects', async () => {
  const tree = memoryTree();
  inputs(tree);
  const { runner } = fakeTools(tree, { '-g --defined-only sdk.o': ['dk_log'] });
  const files = { 'module.toml': C_MODULE, 'src/module.c': 'int x;', 'declared_ids.txt': 'machine pluck\n' };
  const { tools, log } = fakePatchkit(files, C_MODULE);
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.equal(log.pack[0]!.files['declared_ids.txt'], 'machine pluck\n');
});

test('a payload object that the package does not carry is a compile error', async () => {
  const toml = `[[object]]\npath = "build/payload.hex"\nsources = []\n`;
  const tree = memoryTree();
  inputs(tree, []);
  await assert.rejects(
    buildDkm({
      dkmod: new Uint8Array(1),
      device: 'dev-a',
      tools: fakeTools(tree).runner,
      patchkit: fakePatchkit({ 'module.toml': toml }, toml).tools,
      tree,
      sdk: new SdkObject(),
    }),
    /build\/payload\.hex is listed in module\.toml/,
  );
});

test('paths are normalized', () => {
  assert.equal(normalize('/a/./b/../c//d'), '/a/c/d');
});

/** A design root with one set whose glyphs are `ids` (a static 1x1 glyph each), below `ROOT/sdk/design`, as the inputs bundle has it. */
function designRoot(tree: BuildTree, ids: string[]) {
  const put = (p: string, t: string) => tree.put(`${ROOT}/sdk/design/${p}`, enc.encode(t));
  put('design.toml', 'default_set = "s"\n');
  put('tokens.toml', '[sizes]\nknob = [3, 3]\n[margins]\nknob = 0\n');
  put('sets/s/set.toml', 'name = "s"\n');
  for (const id of ids)
    put(
      `sets/s/glyphs/${id}.glyph.mjs`,
      "export default { title: 'T', size: 'knob', draw(p) { p.rect(0, 0, 1, 1); } };",
    );
}

const GLYPH_MODULE = `[[object]]\npath = "build/a.dko.json"\nsources = ["src/a.c"]\n[[object]]\npath = "build/b.dko.json"\nsources = ["src/b.c"]\n`;

test('a module that includes dk_glyphs.h gets the glyph files, with its own glyphs over the set, and links the glyphs it names in its first C object', async () => {
  const tree = memoryTree();
  inputs(tree, []);
  designRoot(tree, ['x/one', 'x/two']);
  const { runner, calls } = fakeTools(tree, {
    '-g --defined-only glyphs.o': ['dk_glyph_x_one', 'dk_glyph_x_two'],
    '-u 0_a.o': [],
  });
  const files = {
    'module.toml': GLYPH_MODULE,
    'src/a.c': '#include <dk_glyphs.h>\nint a = dk_glyph_x_one;',
    'src/b.c': 'int b;',
    // the module's own glyph, which imports a helper next to it
    'glyphs/x/own.glyph.mjs':
      "import { w } from './w.mjs'; export default { title: 'O', size: 'knob', draw(p) { p.rect(0, 0, w, 1); } };",
    'glyphs/x/w.mjs': 'export const w = 2;',
  };
  const { tools, log } = fakePatchkit(files, GLYPH_MODULE, '', null, { includes: true, names: ['dk_glyph_x_one'] });
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });

  assert.deepEqual(log.glyphJson[0]!.glyphs.map((g) => g.id).toSorted(), ['x/one', 'x/own', 'x/two']);
  assert.equal(dec.decode(tree.get(`${MODDIR}/build/gen/dk_glyphs.h`)), '/* header */');
  const compiled = calls.filter((c) => c.tool === 'cc1').map((c) => c.args[c.args.indexOf('-o') - 1]!.split('/').pop());
  assert.deepEqual(
    compiled,
    ['a.c', 'dk_glyphs.c', 'b.c'],
    'the glyph source is compiled once, with the first C object',
  );
  const link = calls.find((c) => c.tool === 'ld' && c.args.includes('--gc-sections'))!;
  assert.deepEqual(
    link.args.slice(-3),
    ['-u', 'dk_glyph_x_one', `${ROOT}/tmp/glyphs.o`],
    'only the glyph the sources name is a root',
  );
  assert.equal(log.glyphJson.length, 1);
});

test('a module that includes dk_glyphs.h nowhere gets no glyph files and compiles no glyph source', async () => {
  const tree = memoryTree();
  inputs(tree, []);
  const { runner, calls } = fakeTools(tree);
  const { tools, log } = fakePatchkit({ 'module.toml': C_MODULE, 'src/module.c': 'int x;' }, C_MODULE);
  await buildDkm({
    dkmod: new Uint8Array(1),
    device: 'dev-a',
    tools: runner,
    patchkit: tools,
    tree,
    sdk: new SdkObject(),
  });
  assert.equal(log.glyphJson.length, 0);
  assert.equal(calls.filter((c) => c.args.some((a) => a.endsWith('dk_glyphs.c'))).length, 0);
  assert.equal(tree.files.has(`${MODDIR}/build/gen/dk_glyphs.h`), false);
});
