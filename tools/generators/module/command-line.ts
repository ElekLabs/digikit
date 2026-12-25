// The command line of `mise run module:new`. It reads every value as the text that was typed: `nx generate` turns a value that looks
// like a number into one before its schema sees it (`--short 007` would arrive as 7), so it is not the way in.
import { parseArgs } from 'node:util';
import { MODULE_KINDS, type ModuleKind } from './module-kind.ts';
import type { Options } from './generator.ts';

export const USAGE = `usage: mise run module:new -- ${MODULE_KINDS.join('|')} AUTHOR/NAME [--dir DIR] [--title T] [--short S] [--no-build]
  service NAME        a service crate of the runtime (services/NAME); it takes no --title or --short
  --dir DIR           write DIR/NAME instead of modules/KIND/AUTHOR/NAME or services/NAME
  --title T           display name (default: the name in Title Case)
  --short S           short name, 3 to 6 characters of A-Z and 0-9 (default: from the name)
  --no-build          do not build the new module`;

const isKind = (text: string): text is ModuleKind => (MODULE_KINDS as readonly string[]).includes(text);

/** The options of the arguments; undefined for --help. */
export function optionsFromArgs(args: string[]): Options | undefined {
  const { values, positionals } = parseArgs({
    args,
    allowPositionals: true,
    allowNegative: true,
    options: {
      dir: { type: 'string' },
      title: { type: 'string' },
      short: { type: 'string' },
      build: { type: 'boolean', default: true },
      help: { type: 'boolean', short: 'h' },
    },
  });
  if (values.help) return undefined;
  const [kind, id, ...extra] = positionals;
  if (kind === undefined || id === undefined || extra.length > 0 || !isKind(kind)) throw new Error(USAGE);
  const { dir, title, short, build } = values;
  return {
    kind,
    id,
    build,
    ...(dir === undefined ? {} : { dir }),
    ...(title === undefined ? {} : { title }),
    ...(short === undefined ? {} : { short }),
  };
}
