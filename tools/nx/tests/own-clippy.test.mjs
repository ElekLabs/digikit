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
const crate = (dir, rest = '') => file(`${dir}/Cargo.toml`, `[package]\nname = "${dir.replaceAll('/', '-')}"\n${rest}`);

describe('ownClippyProjects', () => {
  const manifests = [
    crate('services/new/dks', '[dependencies]\nrules = { path = ".." }\n[workspace]\n'),
    crate('services/new'),
    crate('runtime/thing/src/rs', '[workspace]\n'),
    crate('tests/fixtures/modules/fake', '[workspace]\n'),
  ];
  file('runtime/thing/module.toml', '');
  const projects = ownClippyProjects(root, manifests);

  it('covers a new standalone crate, and neither a workspace member nor a fixture', () => {
    expect(Object.keys(projects).toSorted()).toEqual(['runtime/thing', 'services/new/dks']);
  });
  it('puts a crate inside a project on that project, and names a project of its own otherwise', () => {
    expect(projects['runtime/thing'].name).toBeUndefined();
    expect(projects['services/new/dks'].name).toBe('services-new-dks');
  });
  it('takes the path dependencies as inputs', () => {
    expect(projects['services/new/dks'].targets['rust-clippy'].inputs).toContain(
      '{workspaceRoot}/services/new/**/*.rs',
    );
  });
});
