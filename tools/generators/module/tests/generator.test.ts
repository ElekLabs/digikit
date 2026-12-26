import { createTreeWithEmptyWorkspace } from '@nx/devkit/testing';
import { describe, expect, it } from 'vitest';
import moduleGenerator, { type Options } from '../generator.ts';
import { templateValues } from '../template-values.ts';

const generate = (options: Options) => {
  const tree = createTreeWithEmptyWorkspace();
  const before = tree.listChanges().length;
  moduleGenerator(tree, options);
  return { tree, written: tree.listChanges().slice(before) };
};

describe('the names of a new module', () => {
  it('derives every name from the id', () => {
    expect(templateValues('fx', 'alice-b/tb303_x2')).toEqual({
      ID: 'alice-b/tb303_x2',
      AUTHOR: 'alice-b',
      NAME: 'tb303_x2',
      UPPER: 'TB303_X2',
      TITLE: 'Tb303 X2',
      SHORT: 'TB30',
      TAB: 'TB3',
      CAMEL: 'Tb303X2',
      KEBAB: 'tb303-x2',
    });
  });

  it('gives a service the id of a core module and no author', () => {
    expect(templateValues('service', 'midi')).toMatchObject({
      ID: 'core/services/midi',
      AUTHOR: 'core',
    });
  });

  it('writes a module below its kind and author, a service below services, and either below --dir', () => {
    expect(
      generate({ kind: 'tool', id: 'alice/drone' }).tree.read('modules/tool/alice/drone/module.toml', 'utf8'),
    ).toContain('id = "alice/drone"');
    expect(
      generate({ kind: 'lfo-shape', id: 'alice/wobble' }).tree.read('modules/tool/alice/wobble/module.toml', 'utf8'),
    ).toContain('type = "tool"');
    expect(generate({ kind: 'service', id: 'midi' }).tree.exists('services/midi/src/midi.rs')).toBe(true);
    expect(generate({ kind: 'fx', id: 'alice/drone', dir: 'mine' }).tree.exists('mine/drone/module.toml')).toBe(true);
  });
});

describe('a refused module', () => {
  it.each<Options>([
    { kind: 'fx', id: 'drone' },
    { kind: 'fx', id: 'alice/Drone' },
    { kind: 'fx', id: 'alice/my-drone' },
    { kind: 'fx', id: 'alice/1drone' },
    { kind: 'fx', id: 'core/drone' },
    { kind: 'fx', id: 'framework/drone' },
    { kind: 'fx', id: 'fx/drone' },
    { kind: 'fx', id: 'alice/a_name_of_20_letters' },
    { kind: 'tool', id: 'alice/ab' },
    { kind: 'tool', id: 'alice/drone', short: 'toolong7' },
    { kind: 'service', id: 'alice/sweep' },
    { kind: 'service', id: 'sweep-gen' },
    // names of files that the service template has itself
    { kind: 'service', id: 'records' },
  ])('writes nothing: $kind $id $short', (options) => {
    const tree = createTreeWithEmptyWorkspace();
    const before = tree.listChanges().length;
    expect(() => moduleGenerator(tree, options)).toThrow();
    expect(tree.listChanges()).toHaveLength(before);
  });

  it('refuses a value that nx read as a number, and names the way that takes it', () => {
    const tree = createTreeWithEmptyWorkspace();
    const before = tree.listChanges().length;
    const read = { kind: 'tool', id: 'alice/drone', short: 808 } as unknown as Options;
    expect(() => moduleGenerator(tree, read)).toThrow(/mise run module:new/);
    expect(tree.listChanges()).toHaveLength(before);
  });

  it.each(['dir', 'title', 'short'] as const)('refuses an empty --%s', (name) => {
    const tree = createTreeWithEmptyWorkspace();
    const before = tree.listChanges().length;
    expect(() => moduleGenerator(tree, { kind: 'tool', id: 'alice/drone', [name]: '' })).toThrow(`--${name} is empty`);
    expect(tree.listChanges()).toHaveLength(before);
  });

  it('leaves a folder that exists alone', () => {
    const tree = createTreeWithEmptyWorkspace();
    tree.write('modules/machine/alice/drone/notes.txt', 'mine');
    const before = tree.listChanges().length;
    expect(() => moduleGenerator(tree, { kind: 'machine', id: 'alice/drone' })).toThrow();
    expect(tree.listChanges()).toHaveLength(before);
  });
});
