// The module build in the browser and the desktop app: the files of a `.dkmod` to the `.dkm` of one device, with gcc's `cc1`, `as`, `ld`, `nm`
// and `objcopy` as WebAssembly and patchkit.wasm for what patchkit does itself. The steps and flags are those of `patchkit build` and `pack`
// (packages/patchkit-build/src/build/cf.rs; finding 160 has the table). The output is byte-identical to the native build.
//
// `inputs` is the repository's side of the build: the include folders, `sdk/src` and the glyph design root `sdk/design` below `ROOT`, gcc's headers in `/gcc-include` and the ColdFire libgcc.
import { glyphJsonOf, memorySource } from '@digi/dkglyph/build';
import { parse } from 'smol-toml';
import { CompileError } from '../module-compiler.ts';
import { normalize, type BuildTree } from './build-tree.ts';
import type { SdkObject } from './sdk-object.ts';
import { PatchkitFailure, ToolFailure, type PatchkitTools, type ToolName, type ToolRunner } from './tools.ts';

/** Where the repository's files sit in the tree: gcc embeds source paths in its output, so the same root gives the same bytes. */
export const ROOT = '/digikit';
export const GCC_INCLUDE = '/gcc-include';
export const LIBGCC = '/libgcc-cf54418.a';

const MODULES_IN = `${ROOT}/modules-in`;
const CFLAGS = [
  '-mcpu=54418',
  '-std=c11',
  '-Os',
  '-ffreestanding',
  '-fno-builtin',
  '-fno-pic',
  '-fno-pie',
  '-ffunction-sections',
  '-fdata-sections',
  '-fno-asynchronous-unwind-tables',
  '-fno-unwind-tables',
  '-fno-stack-protector',
  '-Wall',
  '-Wextra',
  '-Werror',
];
// tools/patchkit/toolchain/pins.toml [include] cf: the repository include folders that follow the module's own `build/gen` and `src`
const GLOBAL_INC = [
  'ports/bindings/inc',
  'ports/bindings/include',
  'runtime/core/include',
  'runtime/platform/ui/include',
  'sdk/include',
];
const dec = new TextDecoder();
const enc = new TextEncoder();

interface ObjectEntry {
  path: string;
  sources: string[];
}

function objectsOf(manifest: string): ObjectEntry[] {
  const objects = (parse(manifest) as { object?: { path?: unknown; sources?: unknown }[] }).object ?? [];
  return objects.map((o) => ({
    path: String(o.path),
    sources: Array.isArray(o.sources) ? o.sources.map(String) : [],
  }));
}

const isAsm = (s: string) => s.endsWith('.s') || s.endsWith('.S');
/** An object of SHARC+ sources: assembly under a `dsp` folder. */
const isSharc = (o: ObjectEntry) =>
  o.sources.every((s) => s.endsWith('.s')) && o.sources.some((s) => s.split('/').includes('dsp'));
const lastName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

class Build {
  readonly log: string[] = [];
  private readonly tools: ToolRunner;
  private readonly tree: BuildTree;
  private readonly sdk: SdkObject;
  constructor(tools: ToolRunner, tree: BuildTree, sdk: SdkObject) {
    this.tools = tools;
    this.tree = tree;
    this.sdk = sdk;
  }

  private run(tool: ToolName, args: string[]): Promise<string> {
    this.log.push([tool, args.find((a) => /\.(c|s|o)$/.test(a)) ?? ''].join(' ').trim());
    return this.tools.run(tool, args);
  }

  /** One C or assembly source to a relocatable object. */
  private async compile(src: string, obj: string, includeDirs: string[]): Promise<void> {
    if (isAsm(src)) {
      await this.run('as', ['-mcpu=54418', '-o', obj, src]);
      return;
    }
    const asm = obj.replace(/\.o$/, '.s');
    await this.run('cc1', [
      '-quiet',
      '-dumpbase',
      lastName(src),
      '-dumpbase-ext',
      '.c',
      ...CFLAGS,
      ...includeDirs.map((d) => `-I${d}`),
      '-isystem',
      GCC_INCLUDE,
      src,
      '-o',
      asm,
    ]);
    await this.run('as', ['-mcpu=54418', '-o', obj, asm]);
  }

  private async symbols(obj: string, flags: string[]): Promise<string[]> {
    return (await this.run('nm', [...flags, obj]))
      .split('\n')
      .map((l) => l.trim().split(/\s+/).pop() ?? '')
      .filter(Boolean);
  }

  /**
   * `merged` with the members of the library object `lib` that it leaves undefined, or `named`, linked in (`cf.rs` link_used): `ld -r --gc-sections`
   * from those roots, then the merge. `lib` names its own globals; `merged` is returned unchanged when no root is among them.
   */
  private async linkUsed(tmp: string, merged: string, name: string, lib: string, named: string[]): Promise<string> {
    const globals = new Set(await this.symbols(lib, ['-g', '--defined-only']));
    const roots = [
      ...new Set([...(await this.symbols(merged, ['-u'])), ...named].filter((n) => globals.has(n))),
    ].toSorted();
    if (!roots.length) return merged;
    await this.run('ld', [
      '-r',
      '--gc-sections',
      '-o',
      `${tmp}/${name}-part.o`,
      ...roots.flatMap((r) => ['-u', r]),
      lib,
    ]);
    await this.run('ld', ['-r', '-o', `${tmp}/${name}-linked.o`, merged, `${tmp}/${name}-part.o`]);
    return `${tmp}/${name}-linked.o`;
  }

  private async sdkObject(tmp: string, sdkSources: string[]): Promise<Uint8Array> {
    const sdkObjs: string[] = [];
    for (const [i, s] of sdkSources.entries()) {
      const obj = `${tmp}/sdk${i}.o`;
      await this.compile(
        s,
        obj,
        GLOBAL_INC.map((d) => `${ROOT}/${d}`),
      );
      sdkObjs.push(obj);
    }
    await this.run('ld', ['-r', '-o', `${tmp}/sdk.o`, ...sdkObjs]);
    return this.tree.get(`${tmp}/sdk.o`);
  }

  /**
   * `patchkit build`'s proto_of_sources for ColdFire C: compile, merge, link the SDK members the sources call, link the glyphs the module names
   * from the generated glyph source `glyphs`, resolve the libgcc helpers.
   */
  async protoElf(
    sources: string[],
    includeDirs: string[],
    sdkSources: string[],
    glyphs?: { source: string; names: string[] },
  ): Promise<Uint8Array> {
    const tmp = `${ROOT}/tmp`;
    this.tree.mkdir(tmp);
    const objs: string[] = [];
    for (const [i, s] of sources.entries()) {
      const obj = `${tmp}/${i}_${lastName(s).replace(/\.[^.]+$/, '')}.o`;
      await this.compile(s, obj, includeDirs);
      objs.push(obj);
    }
    let merged = objs[0]!;
    if (objs.length > 1) {
      merged = `${tmp}/all.o`;
      await this.run('ld', ['-r', '-o', merged, ...objs]);
    }
    if (sdkSources.length && sources.some((s) => s.endsWith('.c'))) {
      this.tree.put(`${tmp}/sdk.o`, await this.sdk.get(() => this.sdkObject(tmp, sdkSources)));
      merged = await this.linkUsed(tmp, merged, 'sdk', `${tmp}/sdk.o`, []);
    }
    if (glyphs) {
      await this.compile(glyphs.source, `${tmp}/glyphs.o`, includeDirs);
      merged = await this.linkUsed(tmp, merged, 'glyphs', `${tmp}/glyphs.o`, glyphs.names);
    }
    // the compiler helpers (__udivdi3, ...) from the ColdFire libgcc, made local
    const undefinedNames = await this.symbols(merged, ['-u']);
    if (undefinedNames.length) {
      const helpers = new Set((await this.symbols(LIBGCC, ['-g', '--defined-only'])).filter((n) => n.startsWith('__')));
      if (undefinedNames.some((n) => helpers.has(n))) {
        const before = new Set(await this.symbols(merged, ['-g', '--defined-only']));
        await this.run('ld', ['-r', '-o', `${tmp}/helpers.o`, merged, LIBGCC]);
        const after = await this.symbols(`${tmp}/helpers.o`, ['-g', '--defined-only']);
        const added = [...new Set(after)].filter((n) => !before.has(n)).toSorted();
        // not in place: objcopy's temporary file needs mkstemp, which WASI lacks
        await this.run('objcopy', [
          '--remove-section=.eh_frame',
          ...added.map((n) => `--localize-symbol=${n}`),
          `${tmp}/helpers.o`,
          `${tmp}/helpers-local.o`,
        ]);
        merged = `${tmp}/helpers-local.o`;
      }
    }
    return this.tree.get(merged);
  }
}

function textFiles(tree: BuildTree, dir: string, pattern: RegExp): string[] {
  return tree.list(dir).filter((p) => pattern.test(p));
}

/** The `module.toml` of the repository's modules (the inputs hold them below their repository paths): what a pack reads of the modules a module may require. */
function knownManifests(tree: BuildTree): string[] {
  const roots = ['modules', 'runtime', 'services'].map((r) => `${ROOT}/${r}/`);
  return tree
    .list(ROOT)
    .filter((p) => p.endsWith('/module.toml') && roots.some((r) => p.startsWith(r)))
    .map((p) => dec.decode(tree.get(p)));
}

/** The SHARC+ include files by name, in the order of the native include path (a name found first wins). */
function sharcIncludes(tree: BuildTree, moddir: string, sources: string[]): Record<string, string> {
  const includes: Record<string, string> = {};
  const dirs = [`${moddir}/build/gen`, `${moddir}/src`, `${ROOT}/sdk/dsp/contract`, `${ROOT}/sdk`];
  for (const s of sources) dirs.push(normalize(`${moddir}/${s}`).replace(/\/[^/]*$/, ''));
  for (const d of dirs)
    for (const f of textFiles(tree, d, /\.(inc|s|h)$/)) includes[f.slice(d.length + 1)] ??= dec.decode(tree.get(f));
  return includes;
}

const GLYPH_SOURCE = 'dk_glyphs.c';
const GLYPH_SUFFIXES = ['.c', '.h', '.s', '.S'];

/**
 * The glyph data of a module whose sources include `dk_glyphs.h` (`build::glyphs` in patchkit): the generated files are written to `build/gen`, and
 * the `dk_glyph_*` names the sources spell are returned; null for a module that includes it nowhere, which gets neither file. The pixels come from
 * packages/dkglyph over the design root in the tree (`sdk/design`) with the module's own `glyphs/` folder laid over it, as the native build's
 * `glyphs.mjs json --module`.
 */
async function glyphData(
  patchkit: PatchkitTools,
  tree: BuildTree,
  moddir: string,
  files: Map<string, Uint8Array>,
): Promise<{ names: string[] } | null> {
  const sources: Record<string, string> = {};
  for (const [path, bytes] of files)
    if (GLYPH_SUFFIXES.some((x) => path.endsWith(x))) sources[path] = dec.decode(bytes);
  const uses = patchkit.glyphUses(sources);
  if (!uses.includes) return null;
  const json = await glyphJsonOf(memorySource(tree), `${ROOT}/sdk/design`, { module: moddir });
  for (const [name, text] of Object.entries(patchkit.glyphFiles(JSON.stringify(json)).files))
    tree.put(`${moddir}/build/gen/${name}`, enc.encode(text));
  return { names: uses.names };
}

export interface BuildInput {
  dkmod: Uint8Array;
  device: string;
  tools: ToolRunner;
  patchkit: PatchkitTools;
  /** Holds the inputs (see the top of this file); the module's files are added to it. */
  tree: BuildTree;
  /** Kept between builds over the same inputs. */
  sdk: SdkObject;
}

/** The committed ids of a module's declaration tables, beside its module.toml (patchkit's `ID_LIST`). */
const ID_LIST = 'declared_ids.txt';

/** The `.dkm` of the package for the device, and the steps that ran. Throws `CompileError` for a module that does not build. */
export async function buildDkm({
  dkmod,
  device,
  tools,
  patchkit,
  tree,
  sdk,
}: BuildInput): Promise<{ dkm: Uint8Array; addrmap: string; log: string }> {
  const build = new Build(tools, tree, sdk);
  try {
    const info = patchkit.dkmodInfo(dkmod);
    const files = patchkit.dkmodFiles(dkmod);
    const id = info.id;
    const moddir = `${MODULES_IN}/${id.split('/').pop()}`;
    for (const [path, bytes] of files) tree.put(`${moddir}/${path}`, bytes);
    const manifest = info.module_toml;
    const ids = patchkit.moduleIds(manifest, id); // build/gen/module_ids.h, which `patchkit gen` writes before a native build
    if (ids) tree.put(`${moddir}/build/gen/module_ids.h`, enc.encode(ids));
    // the generated Workbench headers (settings descriptor, query codec) are inputs of the C like module_ids.h; a package holds no `build/`
    const workbench = patchkit.workbench(dkmod);
    for (const [name, text] of Object.entries(workbench?.files ?? {}))
      tree.put(`${moddir}/build/gen/${name}`, enc.encode(text));
    // the glyph data of a module that includes `dk_glyphs.h`: the header and source are inputs of the C like module_ids.h
    const glyphs = await glyphData(patchkit, tree, moddir, files);
    // the generators' shared header and the `generate.c` files their generated wrappers include (the native build adds the folder the same way)
    const generatorDirs = [...files.keys()].some((p) => p.startsWith('generators/')) ? [`${moddir}/generators`] : [];
    // the generated query and glyph sources are compiled with the first ColdFire object that has a C source (two would define them twice)
    let queryTaken: boolean = false;
    let glyphsTaken: boolean = false;
    const sdkSources = textFiles(tree, `${ROOT}/sdk/src`, /\.c$/).toSorted();
    const dkos: Record<string, string> = {};
    for (const o of objectsOf(manifest)) {
      if (o.sources.length === 0) {
        const payload = files.get(o.path); // a payload file of the package (hex text), carried as it is
        if (!payload) throw new CompileError(`${o.path} is listed in module.toml but is not in the package`);
        dkos[o.path] = dec.decode(payload);
      } else if (isSharc(o)) {
        dkos[o.path] = patchkit.sharcObject({
          sources: o.sources.map((s) => dec.decode(tree.get(`${moddir}/${s}`))),
          includes: sharcIncludes(tree, moddir, o.sources),
          defines: [],
        });
        build.log.push(`patchkit sharc ${o.path}`);
      } else {
        const takesQueries: boolean =
          !queryTaken && (workbench?.sources.length ?? 0) > 0 && o.sources.some((s) => s.endsWith('.c'));
        queryTaken ||= takesQueries;
        const takesGlyphs: boolean = glyphs !== null && !glyphsTaken && o.sources.some((s) => s.endsWith('.c'));
        glyphsTaken ||= takesGlyphs;
        const elf = await build.protoElf(
          [
            ...o.sources.map((s) => `${moddir}/${s}`),
            ...(takesQueries ? workbench!.sources.map((s) => `${moddir}/build/gen/${s}`) : []),
          ],
          [`${moddir}/build/gen`, `${moddir}/src`, ...generatorDirs, ...GLOBAL_INC.map((d) => `${ROOT}/${d}`)],
          sdkSources,
          takesGlyphs ? { source: `${moddir}/build/gen/${GLYPH_SOURCE}`, names: glyphs!.names } : undefined,
        );
        dkos[o.path] = patchkit.cfObject(elf, { toolchain: {} });
        build.log.push(`patchkit object ${o.path}`);
      }
    }
    const idList = files.get(ID_LIST);
    const { dkm, addrmap } = patchkit.pack(
      {
        ports: [],
        known: knownManifests(tree),
        modules: [
          {
            manifest,
            // the committed ids of the declaration tables: the pack holds them against the tables
            files: idList ? { ...dkos, [ID_LIST]: dec.decode(idList) } : dkos,
            ...(workbench
              ? { workbench: { runtime_floor: workbench.runtime_floor, descriptor: workbench.descriptor } }
              : {}),
          },
        ],
      },
      id,
      device,
    );
    return { dkm, addrmap, log: build.log.join('\n') };
  } catch (e) {
    if (e instanceof ToolFailure || e instanceof PatchkitFailure) throw new CompileError(e.message);
    throw e;
  }
}
