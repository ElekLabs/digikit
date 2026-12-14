// The Rust edition and rustfmt config a staged file is formatted with, resolved as `cargo fmt` does: the edition of the nearest
// Cargo.toml with a [package] (or the workspace's [workspace.package] edition when the package inherits it), and the nearest
// rustfmt.toml or .rustfmt.toml up the tree. Cargo's own default (2015) applies when no edition is set.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const section = (text, name) => {
  const m = text.match(
    new RegExp(`^\\[${name.replace('.', '\\.')}\\][^\\n]*\\n([\\s\\S]*?)(?=^\\[|(?![\\s\\S]))`, 'm'),
  );
  return m ? m[1] : null;
};

/** The edition a Cargo.toml text declares: a year, 'workspace' (inherited), or null (no [package]); 2015 when unset. */
export function packageEdition(cargoToml) {
  const pkg = section(cargoToml, 'package');
  if (pkg === null) return null;
  const direct = pkg.match(/^\s*edition\s*=\s*"(\d{4})"/m);
  if (direct) return direct[1];
  if (/^\s*edition\.workspace\s*=\s*true/m.test(pkg) || /^\s*edition\s*=\s*\{[^}]*workspace\s*=\s*true/m.test(pkg))
    return 'workspace';
  return '2015';
}

/** The edition a [workspace.package] declares, or null. */
export function workspaceEdition(cargoToml) {
  return section(cargoToml, 'workspace.package')?.match(/^\s*edition\s*=\s*"(\d{4})"/m)?.[1] ?? null;
}

/** Walk up from dir; `read(dir, name)` returns a file's text or null. Returns { edition, configDir }. */
export function resolve(dir, read) {
  let edition = null;
  let configDir = null;
  for (let d = dir; ; d = dirname(d)) {
    if (configDir === null && (read(d, 'rustfmt.toml') !== null || read(d, '.rustfmt.toml') !== null)) configDir = d;
    const toml = read(d, 'Cargo.toml');
    if (toml !== null) {
      const own = edition === null ? packageEdition(toml) : null;
      if (own && own !== 'workspace') edition = own;
      else if (own === 'workspace' || edition === 'workspace')
        edition = workspaceEdition(toml) ?? edition ?? 'workspace';
      if (edition === 'workspace') edition = workspaceEdition(toml) ?? 'workspace';
    }
    if ((edition !== null && edition !== 'workspace' && configDir !== null) || d === dirname(d) || d === '.') break;
  }
  return { edition: edition === 'workspace' || edition === null ? '2015' : edition, configDir };
}

const cache = new Map();
const readFs = (d, name) => {
  const p = join(d, name);
  return existsSync(p) ? readFileSync(p, 'utf8') : null;
};

/** rustfmt arguments for a staged file, cached per directory within one run. */
export function rustfmtArgs(file) {
  const dir = dirname(file);
  if (!cache.has(dir)) cache.set(dir, resolve(dir, readFs));
  const { edition, configDir } = cache.get(dir);
  return ['--edition', edition, ...(configDir ? ['--config-path', configDir] : []), '--emit', 'stdout'];
}
