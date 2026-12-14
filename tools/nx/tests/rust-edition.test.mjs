import { describe, expect, it } from 'vitest';
import { packageEdition, resolve, workspaceEdition } from '../rust-edition.mjs';

const files = (map) => (d, name) => map[`${d}/${name}`] ?? null;

describe('rust edition resolution', () => {
  it('reads the package edition and ignores dependency tables', () => {
    expect(packageEdition('[package]\nname = "a"\nedition = "2021"\n[dependencies]\nx = { edition = "2024" }')).toBe(
      '2021',
    );
    expect(packageEdition('[package]\nname = "b"\nedition = "2024"\n')).toBe('2024');
    expect(packageEdition('[workspace]\nmembers = []\n')).toBeNull();
  });

  it('resolves a 2021 and a 2024 crate from their own manifests', () => {
    const read = files({
      'w/Cargo.toml': '[workspace]\nmembers = ["a", "b"]\n',
      'w/a/Cargo.toml': '[package]\nedition = "2021"\n',
      'w/b/Cargo.toml': '[package]\nedition = "2024"\n',
    });
    expect(resolve('w/a/src', read).edition).toBe('2021');
    expect(resolve('w/b/src/x', read).edition).toBe('2024');
  });

  it('resolves an inherited edition from the workspace manifest, and finds a rustfmt config', () => {
    const read = files({
      'w/Cargo.toml': '[workspace]\nmembers = ["c"]\n[workspace.package]\nedition = "2021"\n',
      'w/rustfmt.toml': 'max_width = 100\n',
      'w/c/Cargo.toml': '[package]\nname = "c"\nedition.workspace = true\n',
    });
    expect(workspaceEdition(read('w', 'Cargo.toml'))).toBe('2021');
    expect(resolve('w/c/src', read)).toEqual({ edition: '2021', configDir: 'w' });
  });
});
