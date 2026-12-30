import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { ownClippyProjects } from '../own-clippy.mjs';

const root = mkdtempSync(join(tmpdir(), 'own-clippy-'));
afterAll(() => rmSync(root, { recursive: true, force: true }));
const file = (path, text) => {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
  return path;
};
const crate = (dir, rest = '', lock = true) => {
  if (lock) file(`${dir}/Cargo.lock`, '');
  return file(`${dir}/Cargo.toml`, `[package]\nname = "${dir.replaceAll('/', '-')}"\n${rest}`);
};

describe('ownClippyProjects', () => {
  const manifests = [
    crate('services/new/dks', '[dependencies]\nrules = { path = ".." }\n[workspace]\n'),
    crate('services/new'),
    crate('runtime/thing/src/rs', '[workspace]\n'),
    crate('tests/fixtures/modules/fake', '[workspace]\n'),
    crate('packages/generated', '[workspace]\n', false),
  ];
  file('runtime/thing/module.toml', '');
  const projects = ownClippyProjects(root, manifests);

  it('covers a new standalone crate, and no workspace member, fixture or crate without a lock', () => {
    expect(Object.keys(projects).toSorted()).toEqual(['runtime/thing', 'services/new/dks']);
  });
  it('puts a crate inside a project on that project, and names a project of its own otherwise', () => {
    expect(projects['runtime/thing'].name).toBeUndefined();
    expect(projects['services/new/dks'].name).toBe('services-new-dks');
  });
  it('takes no file of a path dependency as an input', () => {
    const { inputs } = projects['services/new/dks'].targets['rust-clippy'];
    expect(inputs.every((i) => i.startsWith('{workspaceRoot}/services/new/dks/'))).toBe(true);
  });
});
