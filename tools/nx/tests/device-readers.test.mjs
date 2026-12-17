// The decision of a device file edit by fact: which `[ui]` facts it changes, and which tests use them (tools/nx/device-readers.mjs).
import { describe, expect, it } from 'vitest';
import { accessorsOf, changedUiFacts, deviceFactsOf, usesFacts } from '../device-readers.mjs';

const text = (views, ui = 'brain_ptr = 1', extra = '') => `
[device]
short = "x1"
[ui]
${ui}
[ui.views]
${views}
${extra}
[patch_sets]
emulator = ["a"]
`;
const base = text('settings = 16\nsound_menu = 32');
const sources = {
  'packages/test-support/src/boot-window.ts':
    "export function viewStackFactsOf() { num(ui, 'brain_ptr'); }\nexport function viewClassOf() {}\n",
  'packages/test-support/src/machine-list.ts': 'export function machineListFacts() { file.ui?.machine_list }\n',
  'packages/test-support/src/sound-menu.ts': 'export const soundMenuFacts = () => file.ui?.sound_menu;\n',
};

describe('changedUiFacts', () => {
  it('names the views whose class changed, added or removed', () => {
    expect(changedUiFacts(base, text('settings = 16\nsound_menu = 33'))).toEqual({
      views: ['sound_menu'],
      scalars: [],
      subtables: [],
    });
    expect(changedUiFacts(base, text('settings = 16')).views).toEqual(['sound_menu']);
    expect(changedUiFacts(base, text('settings = 16\nsound_menu = 32\nhelp = 1')).views).toEqual(['help']);
  });
  it('names a scalar of [ui] and a table below it; machine_list is also the view machine_list', () => {
    expect(changedUiFacts(base, base.replace('brain_ptr = 1', 'brain_ptr = 2'))).toEqual({
      views: [],
      scalars: ['brain_ptr'],
      subtables: [],
    });
    expect(
      changedUiFacts(base, text('settings = 16\nsound_menu = 32', 'brain_ptr = 1', '[ui.machine_list]\nvptr = 5')),
    ).toEqual({
      views: ['machine_list'],
      scalars: [],
      subtables: ['machine_list'],
    });
  });
  it('is undefined for another table, a patch set, a comment, a new file or a parse error', () => {
    expect(changedUiFacts(base, base.replace('short = "x1"', 'short = "x2"'))).toBeUndefined();
    expect(changedUiFacts(base, base.replace('["a"]', '["b"]'))).toBeUndefined();
    expect(changedUiFacts(base, `# note\n${base}`)).toBeUndefined();
    expect(changedUiFacts(undefined, base)).toBeUndefined();
    expect(changedUiFacts(base, 'not [ toml')).toBeUndefined();
  });
  it('is undefined when a [ui] edit comes with an edit elsewhere', () => {
    expect(changedUiFacts(base, text('settings = 17').replace('x1', 'x2'))).toBeUndefined();
  });
});

describe('accessorsOf', () => {
  it('finds the helper by the key it names, or by the file named after the table, with its exports', () => {
    expect(accessorsOf({ views: [], scalars: ['brain_ptr'], subtables: [] }, sources)).toEqual([
      { file: 'packages/test-support/src/boot-window.ts', names: ['viewStackFactsOf', 'viewClassOf'] },
    ]);
    expect(accessorsOf({ views: [], scalars: [], subtables: ['sound_menu'] }, sources)).toEqual([
      { file: 'packages/test-support/src/sound-menu.ts', names: ['soundMenuFacts'] },
    ]);
  });
  it('is undefined for a fact that no helper reads', () => {
    expect(accessorsOf({ views: [], scalars: ['nobody'], subtables: [] }, sources)).toBeUndefined();
    expect(accessorsOf({ views: [], scalars: [], subtables: ['nothing'] }, sources)).toBeUndefined();
  });
});

describe('deviceFactsOf', () => {
  it('has no accessors for a views edit and keeps a non-ui edit wide', () => {
    expect(deviceFactsOf(base, text('settings = 17\nsound_menu = 32'), sources)).toEqual({
      views: ['settings'],
      accessors: [],
    });
    expect(deviceFactsOf(base, base.replace('x1', 'x2'), sources)).toBeUndefined();
  });
});

describe('usesFacts', () => {
  const facts = { views: ['sound_menu'], accessors: [{ file: 'a/sound-menu.ts', names: ['soundMenuFacts'] }] };
  const file = (path, body) => ({ path, text: body });
  it('finds a view named in a wait or a viewClassOf call anywhere in the closure', () => {
    expect(
      usesFacts(facts, [file('t.ts', 'x'), file('h.ts', "await ui.tap(k, { until: { view: 'sound_menu' } })")]),
    ).toBe(true);
    expect(usesFacts(facts, [file('h.ts', "viewClassOf(device, 'sound_menu')")])).toBe(true);
  });
  it('does not take another view, or the name outside a wait', () => {
    expect(usesFacts(facts, [file('h.ts', "{ view: 'settings' }; log('sound_menu')")])).toBe(false);
  });
  it('takes a test with a view that is not a literal for every view edit', () => {
    expect(usesFacts(facts, [file('t.ts', 'await ui.tap(k, { until: { view: name } })')])).toBe(true);
    expect(usesFacts(facts, [file('t.ts', 'ui.wait({ view })')])).toBe(true);
    expect(usesFacts(facts, [file('t.ts', 'viewClassOf(rt.session.options.device, name)')])).toBe(true);
    expect(usesFacts({ ...facts, views: [] }, [file('t.ts', 'viewClassOf(device, name)')])).toBe(false);
  });
  it('does not take the pass-through of a test-support helper, or a literal of another view', () => {
    expect(usesFacts(facts, [file('packages/test-support/src/rig/wait-api.ts', 'viewClassOf(device, name)')])).toBe(
      false,
    );
    expect(usesFacts(facts, [file('t.ts', "viewClassOf(rt.session.options.device, 'help_bubble')")])).toBe(false);
  });
  it('finds an export of the helper used by another file, not the helper itself', () => {
    expect(usesFacts(facts, [file('h.ts', 'soundMenuFacts(device)')])).toBe(true);
    expect(usesFacts(facts, [file('a/sound-menu.ts', 'export const soundMenuFacts = 1')])).toBe(false);
  });
});
