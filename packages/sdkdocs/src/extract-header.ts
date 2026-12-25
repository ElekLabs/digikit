import type { Node, Parser } from 'web-tree-sitter';
import { attachComments, type Attached } from './comment-attach.ts';
import { callableOf, declaredName, signatureParts } from './declarator.ts';
import { formatSignature } from './format-signature.ts';
import type { DocSymbol } from './doc-symbol.ts';
import type { EnumSymbol } from './enum-symbol.ts';
import type { EnumeratorSymbol } from './enumerator-symbol.ts';
import type { DocComment } from './doc-comment.ts';
import { parseDocComment } from './doc-comment-parse.ts';
import { squash, summaryOf } from './first-sentence.ts';
import type { HeaderDoc } from './header-doc.ts';
import type { MemberSymbol } from './member-symbol.ts';
import { noSkipped, type Skipped } from './skipped.ts';
import type { StructSymbol } from './struct-symbol.ts';

const wrappers = new Set([
  'preproc_ifdef',
  'preproc_if',
  'preproc_else',
  'preproc_elif',
  'preproc_elifdef',
  'linkage_specification',
  'declaration_list',
]);
const declarations = new Set([
  'declaration',
  'function_definition',
  'type_definition',
  'struct_specifier',
  'enum_specifier',
]);

const alternatives = new Set(['preproc_else', 'preproc_elif', 'preproc_elifdef']);

/**
 * The nodes of a file in order, looking through include guards, conditionals and `extern "C"`. Only the first branch of
 * an `#if` is read: its `#else`/`#elif` alternatives (usually another typedef of the same name) are counted and dropped.
 */
function flat(nodes: readonly Node[], skipped: Skipped): Node[] {
  return nodes.flatMap((n) => {
    if (alternatives.has(n.type)) {
      skipped.alternatives++;
      return [];
    }
    return wrappers.has(n.type) ? flat(n.namedChildren, skipped) : [n];
  });
}

/** Counts the macros among `nodes`; a define without a value is a guard or a flag, not a constant. */
function countMacros(nodes: readonly Node[], skipped: Skipped): void {
  for (const n of nodes) {
    if (n.type === 'preproc_function_def' || (n.type === 'preproc_def' && n.childForFieldName('value')?.text.trim()))
      skipped.macros++;
  }
}

function declaratorsOf(node: Node): Node[] {
  return node.childrenForFieldName('declarator').filter((n): n is Node => n !== null && n.type !== 'comment');
}

/** The declaration's text without the `name` token, whitespace squashed. */
function withoutName(node: Node, name: Node | undefined): string {
  const text = name
    ? node.text.slice(0, name.startIndex - node.startIndex) + node.text.slice(name.endIndex - node.startIndex)
    : node.text;
  return squash(text.replace(/;\s*$/, ''));
}

/** The type of a declaration with its qualifiers, in source order. */
function specifiersOf(node: Node, typeNode: Node | null): string {
  return node.children
    .flatMap((c) => (c && (c.type === 'type_qualifier' || c.id === typeNode?.id) ? [c.text] : []))
    .join(' ');
}

/** Counts the `#if` blocks in a struct or enum body; their members are not read. */
function countBodyConditionals(body: Node, skipped: Skipped): void {
  skipped.bodyConditionals += body.namedChildren.filter(
    (n) => wrappers.has(n.type) && !alternatives.has(n.type),
  ).length;
}

function membersOf(body: Node, skipped: Skipped): MemberSymbol[] {
  countBodyConditionals(body, skipped);
  const fields = attachComments(body.namedChildren, (n) => n.type === 'field_declaration');
  return fields.flatMap(({ node, doc }): MemberSymbol[] =>
    declaratorsOf(node).flatMap((d, i, all): MemberSymbol[] => {
      const name = declaredName(d);
      if (!name) return [];
      const typeNode = node.childForFieldName('type');
      const callable = callableOf(typeNode, d);
      // a member keeps the qualifiers of its type (`const`); a call member is shown without them, as its return type is
      const type = callable ? (typeNode?.text ?? '') : specifiersOf(node, typeNode);
      const declared = `${type} ${d.text}`;
      return [
        {
          kind: 'member',
          name: name.text,
          signature: squash(declared),
          type: squash(
            `${type} ${d.text.slice(0, name.startIndex - d.startIndex)}${d.text.slice(name.endIndex - d.startIndex)}`,
          ),
          callable,
          doc: innerDoc(node, d, all[i + 1]) ?? doc,
          line: node.startPosition.row + 1,
        },
      ];
    }),
  );
}

/** In `uint32_t a, /**< of a *\/ b;`, the comment between two declarators is the doc of the first. */
function innerDoc(node: Node, declarator: Node, next: Node | undefined): DocComment | undefined {
  if (!next) return undefined;
  const comment = node.namedChildren.find(
    (c) => c.type === 'comment' && c.startIndex >= declarator.endIndex && c.endIndex <= next.startIndex,
  );
  return comment && parseDocComment(comment.text);
}

function enumeratorsOf(body: Node, skipped: Skipped): EnumeratorSymbol[] {
  countBodyConditionals(body, skipped);
  return attachComments(body.namedChildren, (n) => n.type === 'enumerator').flatMap(
    ({ node, doc }): EnumeratorSymbol[] => {
      const name = node.childForFieldName('name');
      if (!name) return [];
      return [
        {
          kind: 'enumerator',
          name: name.text,
          value: node.childForFieldName('value')?.text,
          doc,
          line: node.startPosition.row + 1,
        },
      ];
    },
  );
}

/** A struct or enum with a body, named by the typedef name when there is one, else by its tag. */
function aggregate(
  spec: Node,
  typedefName: string | undefined,
  item: Attached,
  skipped: Skipped,
): DocSymbol | undefined {
  const body = spec.childForFieldName('body');
  const name = typedefName ?? spec.childForFieldName('name')?.text;
  if (!body || !name) return undefined;
  const base = { name, doc: item.doc, line: item.node.startPosition.row + 1 };
  if (spec.type === 'enum_specifier')
    return { kind: 'enum', members: enumeratorsOf(body, skipped), ...base } satisfies EnumSymbol;
  return { kind: 'struct', members: membersOf(body, skipped), ...base } satisfies StructSymbol;
}

function symbolsOf(item: Attached, skipped: Skipped): DocSymbol[] {
  const { node, doc } = item;
  const line = node.startPosition.row + 1;
  const typeNode = node.childForFieldName('type');
  if (node.type === 'struct_specifier' || node.type === 'enum_specifier')
    return list(aggregate(node, undefined, item, skipped));
  if (node.type === 'function_definition') {
    const declarator = node.childForFieldName('declarator');
    const name = declaredName(declarator);
    const callable = callableOf(typeNode, declarator);
    if (!name || !callable) return [];
    const body = node.childForFieldName('body');
    const end = (body?.startIndex ?? node.endIndex) - node.startIndex;
    const signature = squash(node.text.slice(0, end));
    const block = formatSignature(signature, signatureParts(node, declarator, end));
    return [{ kind: 'function', name: name.text, signature, block, callable, doc, line }];
  }
  const declarators = declaratorsOf(node);
  const isAggregate = typeNode && (typeNode.type === 'struct_specifier' || typeNode.type === 'enum_specifier');
  if (node.type === 'declaration') {
    if (declarators.length === 0) return isAggregate ? list(aggregate(typeNode, undefined, item, skipped)) : [];
    return declarators.flatMap((d): DocSymbol[] => {
      const name = declaredName(d);
      const callable = callableOf(typeNode, d);
      if (!name) return [];
      if (!callable) {
        skipped.data++;
        return [];
      }
      const signature = squash(node.text.replace(/;\s*$/, ''));
      return [
        {
          kind: 'function',
          name: name.text,
          signature,
          block: formatSignature(signature, signatureParts(node, d, node.text.length)),
          callable,
          doc,
          line,
        },
      ];
    });
  }
  // type_definition
  return declarators.flatMap((d): DocSymbol[] => {
    const name = declaredName(d);
    if (!name) return [];
    if (isAggregate && typeNode.childForFieldName('body')) return list(aggregate(typeNode, name.text, item, skipped));
    const aliasOf = withoutName(node, name).replace(/^typedef\s+/, '');
    // the declaration's own text, else (several names in one typedef) the alias and the name
    const own = declarators.length === 1;
    const signature = own ? squash(node.text.replace(/;\s*$/, '')) : `typedef ${aliasOf} ${name.text}`;
    const parts = own ? signatureParts(node, d, node.text.length) : undefined;
    return [
      {
        kind: 'typedef',
        name: name.text,
        aliasOf,
        block: `${formatSignature(signature, parts)};`,
        callable: callableOf(typeNode, d),
        doc,
        line,
      },
    ];
  });
}

function list<T>(v: T | undefined): T[] {
  return v === undefined ? [] : [v];
}

function leadPattern(path: string): RegExp {
  const p = path.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
  return new RegExp(`^(?:<${p}>|(?:sdk/include/)?${p})\\s*(?::|--|\u2014)\\s*`);
}

/** The comments at the top of a file as one doc (the lead `<path>:` removed) and the summary of the one that names the header. */
function fileDoc(path: string, leading: readonly Node[]): { doc: DocComment | undefined; summary: string } {
  const lead = leadPattern(path);
  // beside a Doxygen comment, an ordinary one is a note for maintainers
  const doxygen = leading.filter((c) => parseDocComment(c.text).style === 'doxygen');
  const comments = doxygen.length > 0 ? doxygen : leading;
  const docs = comments.map((c) => {
    const d = parseDocComment(c.text);
    return { ...d, description: d.description.replace(lead, '') };
  });
  const named = comments.findIndex((c) => lead.test(parseDocComment(c.text).description) || c.text.includes(path));
  const main = docs[named >= 0 ? named : 0];
  if (!main) return { doc: undefined, summary: '' };
  return {
    doc: {
      ...main,
      description: docs
        .map((d) => d.description)
        .filter((d) => d !== '')
        .join('\n\n'),
    },
    summary: summaryOf(main.description),
  };
}

/** Reads the public declarations and their comments of one header. `path` is its path under the include root. */
export function extractHeader(parser: Parser, path: string, source: string): HeaderDoc {
  const tree = parser.parse(source);
  if (!tree) throw new Error(`${path}: the parser returned no tree`);
  try {
    const top = tree.rootNode.namedChildren;
    const leading = top.findIndex((n) => n.type !== 'comment');
    const comments = top.slice(0, leading < 0 ? top.length : leading);
    const { doc, summary } = fileDoc(path, comments);
    const skipped = noSkipped();
    const nodes = flat(top.slice(comments.length), skipped);
    countMacros(nodes, skipped);
    const symbols = attachComments(nodes, (n) => declarations.has(n.type)).flatMap((i) => symbolsOf(i, skipped));
    let parseErrors = 0;
    const count = (n: Node) => {
      // A `#include` of generated data inside an initializer list is not a parse error of the header.
      if (n.type === 'ERROR' && n.text === '#include') return;
      if (n.type === 'ERROR' || n.isMissing) parseErrors++;
      else if (n.hasError) n.children.forEach(count);
    };
    count(tree.rootNode);
    return { path, summary, doc, symbols, parseErrors, skipped };
  } finally {
    tree.delete();
  }
}
