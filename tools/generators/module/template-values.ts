// The values of the tokens of a template (`__ID__`, `__NAME__`, ...) for one new module, and the rules for a name. A refusal is an Error.
import {
  MODULE_DISPLAY_NAME_BYTES,
  RESERVED_MODULE_AUTHORS,
} from '../../../packages/dk-session/src/gen_proto/limits.ts';
import type { ModuleKind } from './module-kind.ts';

const AUTHOR = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const NAME = /^[a-z][a-z0-9]*(_[a-z0-9]+)*$/;
const SHORT = /^[A-Z0-9]{3,6}$/;
/** `[module] name` as `patchkit pack` takes it (the DIGIKIT menu shows it). */
const TITLE_MAX = MODULE_DISPLAY_NAME_BYTES - 1;

export interface TemplateValues {
  ID: string;
  AUTHOR: string;
  NAME: string;
  UPPER: string;
  TITLE: string;
  SHORT: string;
  TAB: string;
  CAMEL: string;
  KEBAB: string;
}

export interface Labels {
  title?: string | undefined;
  short?: string | undefined;
}

const capitalized = (word: string): string => word.slice(0, 1).toUpperCase() + word.slice(1).toLowerCase();

const quoted = (text: string): string => `'${text}'`;

/** The values for the module id `AUTHOR/NAME`. */
function contentValues(id: string, { title, short }: Labels): TemplateValues {
  const slash = id.indexOf('/');
  const author = slash < 0 ? id : id.slice(0, slash);
  const name = slash < 0 ? '' : id.slice(slash + 1);
  if (!AUTHOR.test(author) || !NAME.test(name))
    throw new Error(
      `module id is AUTHOR/NAME (author: lowercase, digits, dashes; name: lower snake case): ${quoted(id)}`,
    );
  if (author === 'core') throw new Error('core modules are internal: pick another author');
  if (author === 'framework') throw new Error('framework is a module type of the core modules, not an author');
  if (RESERVED_MODULE_AUTHORS.includes(author))
    throw new Error(
      `the device keeps digikit's own settings under ${author}/: use your own name or handle as the author`,
    );
  const shown = title ?? name.replaceAll('_', ' ').replaceAll(/[a-z]+/g, capitalized);
  if (shown.length < 1 || shown.length > TITLE_MAX)
    throw new Error(`title is 1 to ${TITLE_MAX} characters (use --title): ${quoted(shown)}`);
  const brief =
    short ??
    name
      .toUpperCase()
      .replaceAll(/[^A-Z0-9]/g, '')
      .slice(0, 4);
  if (!SHORT.test(brief))
    throw new Error(`short name is 3 to 6 characters of A-Z and 0-9 (use --short): ${quoted(brief)}`);
  return {
    ID: id,
    AUTHOR: author,
    NAME: name,
    UPPER: name.toUpperCase(),
    TITLE: shown,
    SHORT: brief,
    TAB: brief.slice(0, 3),
    KEBAB: name.replaceAll('_', '-'),
    CAMEL: name.split('_').map(capitalized).join(''),
  };
}

/** The values for the service `name`: its id is `core/services/NAME` and it has no author and no labels of its own. */
function serviceValues(name: string): TemplateValues {
  if (!NAME.test(name)) throw new Error(`a service name is lower snake case: ${quoted(name)}`);
  return { ...contentValues(`service/${name}`, {}), ID: `core/services/${name}`, AUTHOR: 'core' };
}

export const templateValues = (kind: ModuleKind, id: string, labels: Labels = {}): TemplateValues =>
  kind === 'service' ? serviceValues(id) : contentValues(id, labels);
