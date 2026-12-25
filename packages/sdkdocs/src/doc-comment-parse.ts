import { parse, tokenizers } from 'comment-parser';
import type { DocComment } from './doc-comment.ts';

const doxygenStart = /^\/\*[*!](?![*/])/;

/** True for `/** ... *\/`, `/*! ... *\/` and the trailing forms `/**< ... *\/`. */
export function isDoxygen(raw: string): boolean {
  return doxygenStart.test(raw);
}

function dedent(lines: string[]): string[] {
  const body = lines.filter((l) => l.trim() !== '');
  const starred = body.length > 0 && body.every((l) => /^\s*\*(?!\/)/.test(l));
  const stripped = starred ? lines.map((l) => l.replace(/^\s*\* ?/, '')) : lines;
  const indents = stripped.filter((l) => l.trim() !== '').map((l) => /^ */.exec(l)?.[0].length ?? 0);
  const common = indents.length === 0 ? 0 : Math.min(...indents);
  return stripped.map((l) => l.slice(common).trimEnd());
}

function trimBlank(lines: string[]): string {
  let start = 0;
  let end = lines.length;
  while (start < end && lines[start]?.trim() === '') start++;
  while (end > start && lines[end - 1]?.trim() === '') end--;
  return lines.slice(start, end).join('\n');
}

/** The text of a plain comment: the first line as written, the others with their common indent (and a leading star column) removed. */
function plainText(raw: string): string {
  const inner = raw.replace(/^\/\*+[!<]*/, '').replace(/\*+\/$/, '');
  const [first = '', ...rest] = inner.split('\n');
  return trimBlank([first.trim(), ...dedent(rest)]);
}

const nameAfterTag = tokenizers.name();
const tagTokenizers = [
  tokenizers.tag(),
  (spec: Parameters<typeof nameAfterTag>[0]) => (spec.tag.startsWith('param') ? nameAfterTag(spec) : spec),
  tokenizers.description('preserve'),
];

function blockOf(raw: string) {
  const source = raw.replace(/^\/\*[!*]<?/, '/**');
  return parse(source, { spacing: 'preserve', tokenizers: tagTokenizers })[0];
}

/** Reads one comment (as it stands in the header, with its delimiters). */
export function parseDocComment(raw: string): DocComment {
  const out: DocComment = {
    style: isDoxygen(raw) ? 'doxygen' : 'plain',
    description: '',
    params: [],
    returns: undefined,
    since: undefined,
    notes: [],
    see: [],
    examples: [],
    images: [],
  };
  if (out.style === 'plain') {
    out.description = plainText(raw);
    return out;
  }
  const block = blockOf(raw);
  if (!block) {
    out.description = plainText(raw);
    return out;
  }
  let description = block.description.trim();
  for (const spec of block.tags) {
    const tag = spec.tag.replace(/\[.*$/, '');
    const text = spec.description.trim();
    switch (tag) {
      case 'param':
        out.params.push({ name: spec.name, text });
        break;
      case 'return':
      case 'returns':
        out.returns = text;
        break;
      case 'since':
        out.since = text;
        break;
      case 'file': {
        // Doxygen: the rest of the line names the file, and the text of the page follows.
        const page = text.split('\n').slice(1).join('\n').trim();
        description = [description, page].filter((t) => t !== '').join('\n\n');
        break;
      }
      case 'brief':
        description = description === '' ? text : `${text}\n\n${description}`;
        break;
      case 'see':
        out.see.push([spec.name, text].filter((t) => t !== '').join(' '));
        break;
      case 'code':
        out.examples.push(text);
        break;
      case 'endcode':
        // the text after the block stays with the text of the comment
        description = [description, text].filter((t) => t !== '').join('\n\n');
        break;
      case 'image': {
        // Doxygen: `@image <format> <file> ["caption"]`; the file is a story name here, the only format html.
        const m = /^html\s+(\S+)(?:\s+"([^"]*)")?\s*$/.exec(text);
        if (!m?.[1]) throw new Error(`@image: expected \`@image html <story-name> "caption"\`, got "${text}"`);
        out.images.push({ story: m[1], caption: m[2] });
        break;
      }
      case 'note':
      case 'remark':
        out.notes.push(text);
        break;
      default:
        out.notes.push(
          `${tag[0]?.toUpperCase() ?? ''}${tag.slice(1)}: ${[spec.name, text].filter((s) => s !== '').join(' ')}`,
        );
    }
  }
  out.description = description;
  return out;
}
