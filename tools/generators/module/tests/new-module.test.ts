import { describe, expect, it } from 'vitest';
import { moduleFolder } from '../module-folder.ts';
import type { ModuleKind } from '../module-kind.ts';
import { finishModule, type NewModule } from '../new-module.ts';
import { templateValues } from '../template-values.ts';

const newModule = (kind: ModuleKind, id: string, build = true, dir?: string): NewModule => ({
  kind,
  id,
  build,
  folder: moduleFolder('/repo', kind, templateValues(kind, id), dir),
});

/** Runs the commands of `module` with a `Run` that fails the command holding `failing`; the commands that ran, and the error. */
const commands = (module: NewModule, failing?: string) => {
  const ran: string[] = [];
  let error: unknown;
  try {
    finishModule(module, (command, args) => {
      const line = [command, ...args].join(' ');
      ran.push(line.replace(/^.*tools\.patchkit\.patchkit |^node tools\/nx\/nx\.mjs /, ''));
      return !failing || !line.includes(failing);
    });
  } catch (caught) {
    error = caught;
  }
  return { ran, error };
};

describe('what runs after the files are written', () => {
  it('generates, then builds', () => {
    expect(commands(newModule('fx', 'alice/drone')).ran).toEqual([
      'gen --modules alice/drone',
      'build /repo/modules/fx/alice/drone',
    ]);
    expect(commands(newModule('service', 'midi')).ran).toEqual(['gen', 'run core/services/midi:build-objects']);
  });

  it('does not build with --no-build', () => {
    expect(commands(newModule('fx', 'alice/drone', false)).ran).toEqual(['gen --modules alice/drone']);
    expect(commands(newModule('service', 'midi', false)).ran).toEqual(['gen']);
  });

  it('stops at a failed command and says so', () => {
    const gen = commands(newModule('service', 'midi'), ' gen');
    expect(gen.ran).toEqual(['gen']);
    expect(gen.error).toBeInstanceOf(Error);
    expect(commands(newModule('fx', 'alice/drone'), ' build ').error).toBeInstanceOf(Error);
  });

  it('runs nothing for a service outside services/, where patchkit cannot find it', () => {
    expect(commands(newModule('service', 'midi', true, 'elsewhere')).ran).toEqual([]);
  });
});
