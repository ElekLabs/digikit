// The template of a kind: the files of sdk/templates/KIND, with the tokens replaced in their names and texts.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { ModuleKind } from './module-kind.ts';
import type { TemplateValues } from './template-values.ts';

const TEMPLATES = fileURLToPath(new URL('../../../sdk/templates/', import.meta.url));
const TOKEN = /__(ID|AUTHOR|NAME|UPPER|TITLE|SHORT|TAB|CAMEL|KEBAB)__/g;

export interface TemplateFile {
  path: string;
  text: string;
}

const fill = (text: string, values: TemplateValues): string =>
  text.replaceAll(TOKEN, (_, token: keyof TemplateValues) => values[token]);

/** The files of the new module, by path below its folder. A name that makes two files of the template one is refused. */
export function renderTemplate(kind: ModuleKind, values: TemplateValues): TemplateFile[] {
  const root = join(TEMPLATES, kind);
  const files = readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name))
    .toSorted()
    .map((source) => ({
      path: fill(relative(root, source), values),
      text: fill(readFileSync(source, 'utf8'), values),
    }));
  const paths = new Set(files.map((file) => file.path));
  if (paths.size !== files.length)
    throw new Error(`the name ${values.NAME} is a file name of the ${kind} template: pick another`);
  return files;
}
