// Lint check (run by `pnpm lint`): the port folders `ports/<device>-<version>/` are read from exactly one place per language, and a missing file fails there:
//   TypeScript/JS: packages/devices/src/ports*.ts (`@digi/devices/ports` in node, `@digi/devices/ports-vite` in a bundle)
//   Python:        tools/patchkit/port_files.py
//   Rust:          packages/dkports (re-exported by packages/patchkit/src/port.rs)
// Any other file with a line that names a path into a port folder, or the bare `ports` root (not handed straight to an owner), is a problem: call the owner, or add a reasoned entry below.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const PORT_OWNERS = [
  /^packages\/devices\/src\/ports[^/]*\.ts$/,
  /^packages\/devices\/tests\/ports\.test\.ts$/,
  /^tools\/patchkit\/port_files\.py$/,
  /^tests\/patchkit\/test_port_files\.py$/,
  /^packages\/dkports\/src\/.*\.rs$/,
  /^packages\/patchkit\/src\/port\.rs$/,
];
// Allowed outside the owners, each with its reason. `fns` limits a file entry to the named functions (a Rust `fn` or Python `def` or TS `function` that encloses the line).
export const ALLOW = [
  {
    file: /^(docs\/|ports\/|dist\/|out\/|firmware\/)|node_modules\/|\/target\//,
    why: 'documentation, the port folders themselves and generated or ignored trees',
  },
  {
    file: /^tools\/nx\//,
    why: 'Nx input globs and cache-key builders name port files as inputs of a task; they read none through the owners',
  },
  {
    file: /^tools\/devtools\/emud_key\.py$/,
    why: 'the daemon key names the port files as inputs; it reads none through the owners',
  },
  {
    file: /^runtime\/core\/src\/rs\/src\/package\/loader\/tests\/assembly_tests\.rs$/,
    fns: ['stock_sites', 'the_project_service_binds_the_firmware_slot_byte_from_the_port_file'],
    why: "dkrt cannot take patchkit as a dev-dependency: it has its own workspace and lockfile and is built for the m68k target, so the dev-dependency would put patchkit (loader, coldfire, midir, selache) into the runtime's test inputs and lock. stock_sites hands a port folder to the patchkit CLI; the other reads one concern file",
  },
  {
    file: /^runtime\/core\/src\/rs\/src\/package\/loader\/tests\/assembly_tests\/block_clock\.rs$/,
    fns: ['*'],
    why: 'same as assembly_tests.rs: reads the `link.toml` concern file of each peer-DSP port folder, in one test',
  },
];
// Single lines that name a port path without reading a port folder, each with its reason (a file, a line pattern).
export const SITES = [
  {
    file: /^apps\/desktop\/src-tauri\/build\.rs$/,
    line: /join\("\.\.\/\.\.\/\.\.\/ports"\)/,
    why: 'locates the ports root for patchkit::port::Registry::from_dir on the next line and for cargo rerun-if-changed',
  },
  {
    file: /^apps\/web\/scripts\/gen-modules\.mjs$/,
    line: /join\((?:root|scratch), 'ports'\)/,
    why: 'the root handed to portIds/portText of @digi/devices/ports, and the scratch output folder of `patchkit port build`',
  },
  {
    file: /^packages\/emulator\/boot\/src\/runtime\.rs$/,
    line: /\.\.\/\.\.\/\.\.\/ports/,
    why: 'the test hands a port folder or the root to patchkit::port (concern_text, Registry::from_dir)',
  },
  {
    file: /^packages\/emulator\/engine\/src\/runtime_patch\.rs$/,
    line: /d\.join\("ports"\)\.is_dir\(\)/,
    why: 'finds the repository root by the presence of the folder; reads nothing',
  },
  {
    file: /^packages\/patchkit\/src\/main\.rs$/,
    line: /d\.join\("ports"\)\.is_dir\(\)/,
    why: 'finds the repository root by the presence of the folder; reads nothing',
  },
  {
    file: /^packages\/patchkit\/src\/fixture_card\.rs$/,
    line: /store\.join\("ports"\)/,
    why: 'the card store folder `ports/` the fixture card writes the packed port file into',
  },
  {
    file: /^packages\/patchkit\/src\/(pack|svccheck)\.rs$/,
    line: /\.\.\/\.\.\/ports"\)/,
    why: 'a patchkit unit test hands the ports root to Registry::from_dir (the owner, in the same crate)',
  },
  {
    file: /^packages\/test-support\/src\/rig\/service-files\.ts$/,
    line: /`ports\/\$\{leaf\}`/,
    why: 'the card path of a packed port file in a rig card, not a port folder',
  },
  {
    file: /^(packages\/workbench-core\/tests\/target-store\.test\.ts|runtime\/core\/src\/rs\/src\/package\/loader\/discover\.rs)$/,
    line: /ports\/notes\.txt/,
    why: 'a card file name in a fixture',
  },
  {
    file: /^tests\/devtools\/test_emud_key\.py$/,
    line: /ports/,
    why: 'builds a scratch tree of port folders to prove the daemon key moves with them; it reads none',
  },
  {
    file: /^tools\/patchkit\/pk_services\.py$/,
    line: /work \/ "ports"|f"ports\/\{name\}"/,
    why: 'the scratch output folder of `patchkit port build` and the card path of the packed file',
  },
  { file: /^tools\/coldfire\/addrmap_export\.py$/, line: /no port ports\//, why: 'an error message' },
];
const EXT = /\.(ts|tsx|mjs|astro|py|rs|sh)$/;
// Two shapes name a port folder path, on any line (so a path built on one line and read on another is caught):
//  1. a path into one folder: `ports/<device>-<version>/...`, `ports/*/port.toml`, `ports/${device}`, `../ports/x`. The declarations `ports/fw` and the bindings have their own readers.
//  2. the bare `ports` root as a path segment: join(root, 'ports'), root / "ports", `.join("ports")`, `../ports`. Only a line that hands the root straight to an owner function is let through
//     (`Registry::from_dir(&root.join("ports"))`): the owner then lists and reads the folders.
const NOT_FOLDER = '(?!\\s*[,/]\\s*[\'"`]?(?:fw|bindings)\\b)';
const INTO_FOLDER = [/(?<![\w.-])ports\/(?!fw\b|bindings\b)[\w*${]/, /\.\.\/ports\/(?!fw\b|bindings\b)[\w*${]/];
const ROOT = [new RegExp(`(?:join\\([^)]*|/\\s*)['"\`]ports['"\`]${NOT_FOLDER}`), /\.\.\/ports['"`]/];
const OWNER_CALL = /(?:Registry|Port)::from_dir|port_dirs|port_file_paths|port_text|concern_text|portDirs|loadPorts/;
const isComment = (line) => /^\s*(\/\/|\*|\/\*|#|"""|\/\/\/)/.test(line);
// the card's own `ports/*.dkport` and the build output `dist/ports*` are not port folders
const NOT_PORT_FOLDER = /dkport|dk\.put|dist\/ports|dist['"`],\s*['"`]ports/;

const OWNER_WINDOW = 3;
const enclosing = (lines, index) => {
  for (let i = index; i >= 0; i--) {
    const m = /^\s*(?:pub(?:\([a-z]+\))?\s+)?(?:unsafe\s+)?(?:async\s+)?(?:fn|def|function)\s+(\w+)/.exec(lines[i]);
    if (m) return m[1];
  }
  return '';
};

/** The problems of one file's text: any line outside a comment that names a path into a port folder. */
export const portReaderProblems = (file, text) => {
  const allow = ALLOW.find((a) => a.file.test(file));
  if (allow && !allow.fns) return [];
  const lines = text.split('\n');
  let docstring = false;
  return lines.flatMap((line, index) => {
    if (file.endsWith('.py') && (line.match(/"""/g) ?? []).length % 2 === 1) {
      docstring = !docstring;
      return [];
    }
    if (docstring || isComment(line) || NOT_PORT_FOLDER.test(line)) return [];
    const into = INTO_FOLDER.some((p) => p.test(line));
    const near = lines.slice(Math.max(0, index - OWNER_WINDOW), index + OWNER_WINDOW + 1).join('\n');
    if (!into && !(ROOT.some((p) => p.test(line)) && !OWNER_CALL.test(near))) return [];
    if (SITES.some((s) => s.file.test(file) && s.line.test(line))) return [];
    if (allow && (allow.fns.includes('*') || allow.fns.includes(enclosing(lines, index)))) return [];
    return [
      `${file}:${index + 1}: names a port folder path; read port files through @digi/devices/ports, tools.patchkit.port_files or patchkit::port (or add a reasoned entry to SITES)`,
    ];
  });
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
  const files = execFileSync('git', ['ls-files'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 26 })
    .split('\n')
    .filter((f) => EXT.test(f) && !PORT_OWNERS.some((o) => o.test(f)));
  const problems = files.flatMap((f) => portReaderProblems(f, readFileSync(join(root, f), 'utf8')));
  if (problems.length) {
    console.error(`check-port-readers: ${problems.length} problem(s)\n${problems.map((p) => `  ${p}`).join('\n')}`);
    process.exit(1);
  }
  console.log(`check-port-readers: ok (${files.length} files)`);
}
