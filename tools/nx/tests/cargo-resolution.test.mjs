import { describe, expect, it } from 'vitest';
import { gainedEdge, resolutionMoved } from '../cargo-resolution.mjs';

const pkg = (features = [], deps = []) => ({ features, deps });
const N = (key) => `${key}|normal|`;
const base = () =>
  new Map([
    ['app@0.1.0+path', pkg([], [N('serde@1.0.0+registry')])],
    ['serde@1.0.0+registry', pkg(['std'])],
  ]);

describe('resolutionMoved', () => {
  it('is false for a new crate', () => {
    const after = base();
    after.set('rand@0.8.0+registry', pkg());
    expect(resolutionMoved(base(), after)).toBe(false);
  });
  it('is true when a feature is added to an existing crate', () => {
    const after = base();
    after.set('serde@1.0.0+registry', pkg(['derive', 'std']));
    expect(resolutionMoved(base(), after)).toBe(true);
  });
  it('is true when a feature is removed from an existing crate', () => {
    const after = base();
    after.set('serde@1.0.0+registry', pkg());
    expect(resolutionMoved(base(), after)).toBe(true);
  });
  it('is false when an existing crate gains a dependency on a new crate', () => {
    const after = base();
    after.set('app@0.1.0+path', pkg([], [N('rand@0.8.0+registry'), N('serde@1.0.0+registry')]));
    after.set('rand@0.8.0+registry', pkg());
    expect(resolutionMoved(base(), after)).toBe(false);
  });
  it('is true when an existing crate loses a dependency on a crate that stays', () => {
    const after = base();
    after.set('app@0.1.0+path', pkg());
    expect(resolutionMoved(base(), after)).toBe(true);
  });
  it('is false when a crate swaps a dependency for a renamed one', () => {
    const before = base();
    before.set('old@0.1.0+path', pkg());
    before.set('app@0.1.0+path', pkg([], [N('old@0.1.0+path')]));
    const after = base();
    after.set('new@0.1.0+path', pkg());
    after.set('app@0.1.0+path', pkg([], [N('new@0.1.0+path')]));
    expect(resolutionMoved(before, after)).toBe(false);
  });
  it('is false when an existing crate gains a dependency on an existing crate', () => {
    const before = base();
    before.set('rand@0.8.0+registry', pkg());
    const after = new Map(before);
    after.set('app@0.1.0+path', pkg([], [N('rand@0.8.0+registry'), N('serde@1.0.0+registry')]));
    expect(resolutionMoved(before, after)).toBe(false);
  });
  it('is true for a version bump', () => {
    const after = new Map(base());
    after.delete('serde@1.0.0+registry');
    after.set('serde@1.0.1+registry', pkg(['std']));
    after.set('app@0.1.0+path', pkg([], [N('serde@1.0.1+registry')]));
    expect(resolutionMoved(base(), after)).toBe(true);
  });
  it('is true when a path crate keeps name and version but moves to another manifest path', () => {
    const before = new Map([['foo@0.1.0+path:a/foo/Cargo.toml', pkg()]]);
    const after = new Map([['foo@0.1.0+path:b/foo/Cargo.toml', pkg()]]);
    expect(resolutionMoved(before, after)).toBe(true);
  });
  it('is false for a removed crate whose name is gone while the shared packages stay', () => {
    const before = base();
    before.set('old@1.0.0+registry', pkg());
    expect(resolutionMoved(before, base())).toBe(false);
  });
  it('is true when a side is null', () => {
    expect(resolutionMoved(null, base())).toBe(true);
    expect(resolutionMoved(base(), null)).toBe(true);
  });
  it('is true when an edge changes from normal to build', () => {
    const after = base();
    after.set('app@0.1.0+path', pkg([], ['serde@1.0.0+registry|build|']));
    expect(resolutionMoved(base(), after)).toBe(true);
  });
  it('is true when an edge moves to a target-specific dependency', () => {
    const after = base();
    after.set('app@0.1.0+path', pkg([], ['serde@1.0.0+registry|normal|cfg(unix)']));
    expect(resolutionMoved(base(), after)).toBe(true);
  });
});

describe('gainedEdge', () => {
  const app = 'app@0.1.0+path:a/Cargo.toml';
  const lib = 'lib@0.1.0+path:b/Cargo.toml';
  const before = new Map([
    [app, pkg()],
    [lib, pkg()],
  ]);
  it('names the crate that gains a dependency on an existing crate, and no other', () => {
    const after = new Map(before).set(app, pkg([], [N(lib)]));
    expect(gainedEdge(before, after, 'a/Cargo.toml')).toBe(true);
    expect(gainedEdge(before, after, 'b/Cargo.toml')).toBe(false);
  });
  it('is false for a dependency on a new crate', () => {
    const after = new Map(before).set(app, pkg([], [N('rand@0.8.0+registry')]));
    expect(gainedEdge(before, after.set('rand@0.8.0+registry', pkg()), 'a/Cargo.toml')).toBe(false);
  });
});
