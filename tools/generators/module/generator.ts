// The Nx generator of `mise run module:new`: a new module from a template. Every check is made before a file is written; what
// follows runs after the tree is written (new-module.ts).
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import type { Tree } from '@nx/devkit';
import { moduleFolder } from './module-folder.ts';
import { moduleCommand } from './module-command.ts';
import type { ModuleKind } from './module-kind.ts';
import { finishModule, type NewModule, type Perform } from './new-module.ts';
import { renderTemplate } from './template.ts';
import { templateValues } from './template-values.ts';

export interface Options {
  kind: ModuleKind;
  id: string;
  dir?: string;
  title?: string;
  short?: string;
  build?: boolean;
}

export default function moduleGenerator(tree: Tree, options: Options): () => void {
  const { kind, id, dir } = options;
  const values = templateValues(kind, id, options);
  const folder = moduleFolder(tree.root, kind, values, dir);
  if (tree.exists(folder.fromRoot)) throw new Error(`${folder.shown} exists`);
  for (const file of renderTemplate(kind, values)) tree.write(join(folder.fromRoot, file.path), file.text);

  return () => {
    console.log(`created ${folder.shown}`);
    const module: NewModule = { kind, id, folder, build: options.build ?? true };
    const perform: Perform = (step) => {
      const { command, args, env, again } = moduleCommand(module, step, process.env['PATCHKIT_MODULES']);
      const run = spawnSync(command, args, { cwd: tree.root, stdio: 'inherit', env: { ...process.env, ...env } });
      return run.status === 0 ? undefined : again;
    };
    for (const line of finishModule(module, perform)) console.log(line);
  };
}
