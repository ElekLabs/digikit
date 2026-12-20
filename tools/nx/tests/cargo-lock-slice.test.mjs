import { describe, expect, it } from 'vitest';
import { sliceOf } from '../cargo-lock-slice.mjs';

const pkg = (name, version, deps = [], source = true) =>
  `[[package]]\nname = "${name}"\nversion = "${version}"\n` +
  (source ? `source = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "${name}${version}"\n` : '') +
  (deps.length ? `dependencies = [\n${deps.map((d) => ` "${d}",\n`).join('')}]\n` : '') +
  '\n';

const lockOf = (extra = '') =>
  'version = 4\n\n' +
  pkg('app', '0.1.0', ['shared', 'tauri'], false) +
  pkg('tool', '0.1.0', ['shared', 'serde 1.0.1'], false) +
  pkg('shared', '0.1.0', ['serde 1.0.1'], false) +
  pkg('serde', '1.0.1') +
  pkg('serde', '2.0.0') +
  pkg('tauri', '2.0.0', ['wry']) +
  pkg('wry', '1.0.0') +
  extra;

const ROOT = '[workspace]\nmembers = ["app", "tool", "shared"]\n[profile.release]\nopt-level = 3\n';
const MEMBER = (name, body = '') => `[package]\nname = "${name}"\n${body}`;
const members = (extra = {}) => ({
  app: MEMBER('app'),
  tool: MEMBER('tool'),
  shared: MEMBER('shared'),
  ...extra,
});
const slice = (packages, { lock = lockOf(), root = ROOT, files = members() } = {}) =>
  sliceOf({ lock, root, members: files }, packages);

describe('the slice of Cargo.lock for a package', () => {
  it('moves with a crate of the closure and with nothing else', () => {
    const bumped = lockOf().replace('name = "wry"\nversion = "1.0.0"', 'name = "wry"\nversion = "1.0.1"');
    expect(slice(['app'], { lock: bumped })).not.toBe(slice(['app']));
    expect(slice(['tool'], { lock: bumped })).toBe(slice(['tool']));
  });

  it('follows a dependency string with a version to that version only', () => {
    const bumped = lockOf().replace('checksum = "serde2.0.0"', 'checksum = "other"');
    expect(slice(['tool'], { lock: bumped })).toBe(slice(['tool']));
    const bumpedUsed = lockOf().replace('checksum = "serde1.0.1"', 'checksum = "other"');
    expect(slice(['tool'], { lock: bumpedUsed })).not.toBe(slice(['tool']));
  });

  it('moves with the dependencies of a workspace crate of the closure', () => {
    const moved = lockOf().replace('name = "shared"\nversion = "0.1.0"', 'name = "shared"\nversion = "0.1.1"');
    expect(slice(['tool'], { lock: moved })).not.toBe(slice(['tool']));
  });

  it('keeps the profile in every slice and the other root tables out', () => {
    const faster = ROOT.replace('opt-level = 3', 'opt-level = 2');
    expect(slice(['tool'], { root: faster })).not.toBe(slice(['tool']));
    const resolver = ROOT.replace('[workspace]\n', '[workspace]\nresolver = "3"\n');
    expect(slice(['tool'], { root: resolver })).not.toBe(slice(['tool']));
    const members2 = ROOT.replace('"shared"]', '"shared", "other"]');
    expect(slice(['tool'], { root: members2 })).toBe(slice(['tool']));
  });

  it('takes a workspace dependency only for the crates that inherit it', () => {
    const root = (version) => `${ROOT}[workspace.dependencies]\nserde = "${version}"\nwry = "1"\n`;
    const files = members({ tool: MEMBER('tool', '[dependencies]\nserde = { workspace = true }\n') });
    expect(slice(['tool'], { root: root('1.0.1'), files })).not.toBe(slice(['tool'], { root: root('1.0.2'), files }));
    expect(slice(['app'], { root: root('1.0.1'), files })).toBe(slice(['app'], { root: root('1.0.2'), files }));
  });

  it('takes the workspace package fields only for a crate that inherits them', () => {
    const root = (license) => `${ROOT}[workspace.package]\nlicense = "${license}"\n`;
    const files = members({ app: MEMBER('app', 'license.workspace = true\n') });
    expect(slice(['app'], { root: root('A'), files })).not.toBe(slice(['app'], { root: root('B'), files }));
    expect(slice(['tool'], { root: root('A'), files })).toBe(slice(['tool'], { root: root('B'), files }));
  });

  it('falls back to the whole files when it cannot decide', () => {
    const unknown = slice(['missing']);
    expect(unknown.startsWith('whole:')).toBe(true);
    expect(slice(['app'], { lock: lockOf('garbage = [') }).startsWith('whole:')).toBe(true);
    expect(slice(['app'], { lock: lockOf().replace(' "wry",\n', ' "nowhere",\n') }).startsWith('whole:')).toBe(true);
    const wide = (lock) => slice(['missing'], { lock });
    expect(wide(lockOf())).not.toBe(wide(lockOf().replace('1.0.0', '1.0.1')));
  });
});
