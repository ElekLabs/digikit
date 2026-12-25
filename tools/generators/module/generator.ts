// `mise run module:new`: a new module from a template. Every check is made before a file is written; the commands that follow run
// after Nx wrote the files (new-module.ts).
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import type { Tree } from '@nx/devkit';
import { moduleFolder } from './module-folder.ts';
import type { ModuleKind } from './module-kind.ts';
import { finishModule, type Run } from './new-module.ts';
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

  const run: Run = (command, args, env) =>
    spawnSync(command, args, { cwd: tree.root, stdio: 'inherit', env: { ...process.env, ...env } }).status === 0;
  return () => {
    console.log(`created ${folder.shown}`);
    const module = { kind, id, folder, build: options.build ?? true };
    for (const line of finishModule(module, run, process.env['PATCHKIT_MODULES'])) console.log(line);
  };
}
