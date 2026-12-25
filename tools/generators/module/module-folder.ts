// Where a new module goes: services/NAME, modules/KIND/AUTHOR/NAME, or NAME below the folder of --dir.
import { join, relative, resolve } from 'node:path';
import type { ModuleKind } from './module-kind.ts';
import type { TemplateValues } from './template-values.ts';

export interface ModuleFolder {
  /** The folder, absolute. */
  absolute: string;
  /** The folder below the repository root (it begins with `..` when it is outside). */
  fromRoot: string;
  /** How a message names it: below the root when it is inside, else absolute. */
  shown: string;
  /** Whether the folder is in the module roots of the repository that the kind has by default. */
  inPlace: boolean;
}

export function moduleFolder(root: string, kind: ModuleKind, values: TemplateValues, dir?: string): ModuleFolder {
  const usual = kind === 'service' ? 'services' : join('modules', kind, values.AUTHOR);
  const absolute = resolve(root, dir ?? usual, values.NAME);
  const fromRoot = relative(root, absolute);
  return {
    absolute,
    fromRoot,
    shown: fromRoot.startsWith('..') ? absolute : fromRoot,
    inPlace: fromRoot === join(usual, values.NAME),
  };
}
