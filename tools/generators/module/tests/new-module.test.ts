import { describe, expect, it } from 'vitest';
import { moduleFolder } from '../module-folder.ts';
import type { ModuleKind } from '../module-kind.ts';
import { finishModule, type NewModule, type Step } from '../new-module.ts';
import { templateValues } from '../template-values.ts';

const newModule = (kind: ModuleKind, id: string, build = true, dir?: string): NewModule => ({
  kind,
  id,
  build,
  folder: moduleFolder('/repo', kind, templateValues(kind, id), dir),
});

/** The steps that ran when `failing` fails, and what `finishModule` threw. */
const finish = (module: NewModule, failing?: Step) => {
  const ran: Step[] = [];
  let error: unknown;
  try {
    finishModule(module, (step) => {
      ran.push(step);
      return step === failing ? 'again' : undefined;
    });
  } catch (caught) {
    error = caught;
  }
  return { ran, error };
};

describe('what runs after the files are written', () => {
  it.each<[ModuleKind, string]>([
    ['fx', 'alice/drone'],
    ['service', 'midi'],
  ])('a new %s is generated, then built, and only generated with --no-build', (kind, id) => {
    expect(finish(newModule(kind, id))).toEqual({ ran: ['generate', 'build'], error: undefined });
    expect(finish(newModule(kind, id, false))).toEqual({ ran: ['generate'], error: undefined });
  });

  it('runs nothing for a service outside services/, where patchkit cannot find it', () => {
    expect(finish(newModule('service', 'midi', true, 'elsewhere')).ran).toEqual([]);
  });

  it('stops at the failed step and throws', () => {
    const generate = finish(newModule('fx', 'alice/drone'), 'generate');
    expect(generate.ran).toEqual(['generate']);
    expect(generate.error).toBeInstanceOf(Error);
    expect(finish(newModule('service', 'midi'), 'build').error).toBeInstanceOf(Error);
  });
});
