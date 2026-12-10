// Lint check (run by `pnpm lint`): the port folders `ports/<device>-<version>/` are read from exactly one place per language, and a missing file fails there:
//   TypeScript/JS: packages/devices/src/ports*.ts (`@digi/devices/ports` in node, `@digi/devices/ports-vite` in a bundle)
//   Python:        tools/patchkit/port_files.py
//   Rust:          packages/patchkit/src/port.rs
// Any other file that builds a path into a port folder (a `ports` path segment that is not `ports/fw` or `ports/bindings`, `dist/ports` or the card's `ports/*.dkport`)
// that is also passed to a file-system call on the same line is a problem: call the owner. The declarations `ports/fw` have their own readers (patchkit gen, port_resolve.py) and are not checked here.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const PORT_OWNERS = [
  /^packages\/devices\/src\/ports[^/]*\.ts$/,
  /^packages\/devices\/tests\/ports\.test\.ts$/,
  /^tools\/patchkit\/port_files\.py$/,
  /^tests\/patchkit\/test_port_files\.py$/,
  /^packages\/patchkit\/src\/port\.rs$/,
  // Rust tests of the runtime crate `dkrt`, which cannot depend on patchkit (the owner) without making its tests an input of the runtime's; they read one concern file
  // each. Move them into patchkit's tests, or give the crate a reader, to drop these two lines.
  /^runtime\/core\/src\/rs\/src\/package\/loader\/tests\/assembly_tests\.rs$/,
  /^runtime\/core\/src\/rs\/src\/package\/loader\/tests\/assembly_tests\/block_clock\.rs$/,
];
const EXT = /\.(ts|tsx|mjs|astro|py|rs|sh)$/;
// tools/nx and tools/devtools/emud_key.py hold the Nx input globs of the ports (a key names files; it reads none through the owners)
const SKIP =
  /^(docs\/|ports\/|dist\/|out\/|firmware\/|tools\/nx\/|tools\/devtools\/emud_key\.py)|node_modules\/|\/target\//;
const NOT_FOLDER = '(?!\\s*[,/]\\s*[\'"`]?(?:fw|bindings)\\b)';
const PATTERNS = [
  // a path string into a port folder: ports/<device>-<version>/usb.toml, ports/*/port.toml, ports/${device}-${v}/
  /(?<![\w-])ports\/(?!fw\b|bindings\b)[\w*${<]/,
  // ../ports, join(root, 'ports'), root / "ports", .join("ports")
  new RegExp(`\\.\\./ports['"\`/]`),
  new RegExp(`(?:join\\([^)]*|/\\s*)['"\`]ports['"\`]${NOT_FOLDER}`),
  new RegExp(`\\.join\\(\\s*"ports"\\s*\\)`),
];
// a read: a line that names a port path and also calls a file-system function on it (a directory handed to an owner, `Registry::from_dir(&root.join("ports"))`, is no read)
const FS =
  /read_?[Ff]ile|read_?[Dd]ir|read_to_string|read_text|read_bytes|fs::read|File::open|include_str|existsSync|\.exists\(|is_file|iterdir|rglob|\bglob|listdir|\bopen\(|statSync|walk/;
const isComment = (line) => /^\s*(\/\/|\*|\/\*|#|"""|\/\/\/)/.test(line);

/** The problems of one file's text: a line outside a comment that builds a path into a port folder. */
export const portReaderProblems = (file, text) =>
  text
    .split('\n')
    .flatMap((line, index) =>
      isComment(line) ||
      /dkport|dk\.put|dist\/ports|dist['"`],\s*['"`]ports/.test(line) ||
      !(PATTERNS.some((p) => p.test(line)) && FS.test(line))
        ? []
        : [
            `${file}:${index + 1}: reads a port folder directly; use @digi/devices/ports, tools.patchkit.port_files or patchkit::port`,
          ],
    );

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
  const files = execFileSync('git', ['ls-files'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 26 })
    .split('\n')
    .filter((f) => EXT.test(f) && !SKIP.test(f) && !PORT_OWNERS.some((o) => o.test(f)));
  const problems = files.flatMap((f) => portReaderProblems(f, readFileSync(join(root, f), 'utf8')));
  if (problems.length) {
    console.error(`check-port-readers: ${problems.length} problem(s)\n${problems.map((p) => `  ${p}`).join('\n')}`);
    process.exit(1);
  }
  console.log(`check-port-readers: ok (${files.length} files)`);
}
