import { describe, expect, it } from 'vitest';
import { resolveSdkLink, sdkHref, sdkRoute } from '../src/docs/sdk-route.mjs';
import { sdkMenu } from '../src/docs/sdk-tree';

const ids = new Set([
  'index',
  'dk/index',
  'dk/gen/index',
  'dk/gen/imports',
  'dk/gen/imports/index',
  'dk/gen/imports/fx',
]);

describe('sdkRoute', () => {
  it('keeps .h for a header and puts an index at its folder, so a header and a folder never clash', () => {
    expect(sdkRoute('index')).toBe('');
    expect(sdkRoute('dk/gen/index')).toBe('dk/gen/');
    expect(sdkRoute('dk/gen/imports')).toBe('dk/gen/imports.h/');
    expect(sdkRoute('dk/gen/imports/index')).toBe('dk/gen/imports/');
    expect(sdkHref('/site', 'dk/gen/imports')).toBe('/site/docs/sdk/dk/gen/imports.h/');
  });
});

describe('resolveSdkLink', () => {
  const link = (fromId: string, url: string) => resolveSdkLink({ fromId, url, ids, base: '/' });
  it('resolves against the page and keeps the anchor', () => {
    expect(link('dk/gen/index', 'imports.md#a')).toBe('/docs/sdk/dk/gen/imports.h/#a');
    expect(link('dk/gen/imports/index', '../index.md')).toBe('/docs/sdk/dk/gen/');
    expect(link('dk/gen/imports/fx', '../../../index.md')).toBe('/docs/sdk/');
  });
  it('leaves other links alone', () => {
    expect(link('index', 'https://x.org/a.md')).toBeUndefined();
    expect(link('index', '#top')).toBeUndefined();
  });
  it('fails on a missing page or one outside the tree, naming both', () => {
    expect(() => link('dk/gen/index', 'nope.md')).toThrow(/dk\/gen\/index.*nope\.md/);
    expect(() => link('index', '../x.md')).toThrow(/outside|not a page/);
  });
});

describe('sdkMenu', () => {
  const e = (id: string, data: object) => ({ id, data: { title: id, order: 0, ...data } }) as never;
  it('orders totally: by index order, then folders without an index by path; an index names its folder', () => {
    const menu = sdkMenu([
      e('b/index', { kind: 'index', area: 'b', order: 5, title: 'Area b' }),
      e('z/x', { kind: 'header', area: 'z', order: 9 }),
      e('a/x', { kind: 'header', area: 'a', order: 8 }),
      e('b/t/y', { kind: 'header', area: 'b', tier: 't2', order: 7 }),
      e('b/t/x', { kind: 'header', area: 'b', tier: 't1', order: 6 }),
    ]);
    expect(menu.areas.map((a) => a.name)).toEqual(['Area b', 'a', 'z']);
    expect(menu.areas[0].groups.map((g) => g.name)).toEqual(['t1', 't2']);
  });
  it('puts grouped areas in sections, generated pages apart, and leaves hidden pages out', () => {
    const menu = sdkMenu([
      e('ui/x', { kind: 'header', area: 'ui' }),
      e('b/index', { kind: 'index', area: 'b', group: 'Two', order: 2 }),
      e('a/index', { kind: 'index', area: 'a', group: 'One', order: 1 }),
      e('a/gen/index', { kind: 'index', area: 'a', group: 'One', hidden: true, order: 3 }),
      e('a/gen/x', { kind: 'header', area: 'a', group: 'One', generated: true }),
    ]);
    expect(menu.areas.map((a) => a.path)).toEqual(['ui']);
    expect(menu.sections.map((s) => [s.name, s.areas.map((a) => a.path)])).toEqual([
      ['One', ['a']],
      ['Two', ['b']],
    ]);
    const a = menu.sections[0].areas[0];
    expect([a.index?.id, a.pages, a.generated.map((p) => p.id)]).toEqual(['a/index', [], ['a/gen/x']]);
  });
});
