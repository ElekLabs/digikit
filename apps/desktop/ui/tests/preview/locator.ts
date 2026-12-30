// How a preview test names an element: a control by its role and accessible name (`byRole`), a region, row or state that has no
// accessible name by its `data-testid` (`byTestId`). Never by a CSS class, a position or a partial attribute match (docs/TESTING.md "Selectors").
// A Locator is also a JavaScript expression: interpolate it into `eval` and `until` code, where it is the element (or null),
// and `.all` is the array of every match. The page resolves it with `PICK`, installed on every new document by `PreviewPage`.

/** What a locator may be matched against: a string is the whole name, a RegExp a pattern of it. */
export type Name = string | RegExp;

/** A RegExp without `g` and `y`: those keep a `lastIndex`, so the same name would match on one call and not on the next. */
const literal = (name: Name | undefined) =>
  name === undefined
    ? 'undefined'
    : typeof name === 'string'
      ? JSON.stringify(name)
      : String(new RegExp(name.source, name.flags.replace(/[gy]/g, '')));

export class Locator {
  private readonly call: string;
  /** What the locator says in a failure message. */
  readonly label: string;

  constructor(call: string, label: string) {
    this.call = call;
    this.label = label;
  }

  /** The first match, or null: the locator as an expression. */
  toString(): string {
    return `__pick.first(${this.call})`;
  }

  /** Every match, in document order, as an array expression. */
  get all(): string {
    return `__pick.all(${this.call})`;
  }
}

export type Target = string | Locator;

/** A control (or a landmark) by its ARIA role, from the role attribute or the tag, and by its accessible name; no name matches any. */
export function byRole(role: string, name?: Name, options: { within?: Locator } = {}): Locator {
  const within = options.within ? String(options.within) : 'null';
  return new Locator(
    `${JSON.stringify(role)}, ${literal(name)}, ${within}`,
    `${role}${name === undefined ? '' : ` ${literal(name)}`}`,
  );
}

/** A region, row or state that has no accessible name, by the `data-testid` the component gives it. */
export function byTestId(id: string): Locator {
  return new Locator(`undefined, undefined, null, ${JSON.stringify(id)}`, `test id ${id}`);
}

/**
 * The page side: the role of an element is its role attribute or the implicit role of its tag; its name is aria-labelledby (the referenced nodes that exist and are not aria-hidden), aria-label,
 * its label, its text (without what is aria-hidden) and last its title. Only what is shown counts (not hidden, not under aria-hidden), so a closed menu has no items.
 */
export const PICK = `(() => {
  const IMPLICIT = { button: 'button', a: 'link', select: 'combobox', textarea: 'textbox', dialog: 'dialog', nav: 'navigation',
    ul: 'list', li: 'listitem', h1: 'heading', h2: 'heading', h3: 'heading', main: 'main', progress: 'progressbar', img: 'img' };
  const INPUT = { checkbox: 'checkbox', radio: 'radio', button: 'button', submit: 'button', range: 'slider' };
  const clean = (s) => (s ?? '').replace(/\\s+/g, ' ').trim();
  const roleOf = (el) => el.getAttribute('role') || (el.localName === 'input' ? INPUT[el.type] ?? 'textbox' : IMPLICIT[el.localName]);
  const textOf = (node) => node.nodeType === 3 ? node.data : node.nodeType === 1 && node.getAttribute('aria-hidden') !== 'true' ? [...node.childNodes].map(textOf).join('') : '';
  const nameOf = (el) => {
    // the referenced nodes that exist and are not aria-hidden; when none gives a name the other sources follow
    const by = clean((el.getAttribute('aria-labelledby') ?? '').split(' ').map((id) => document.getElementById(id)).filter(Boolean).map(textOf).join(' '));
    return by || clean(el.getAttribute('aria-label')) || clean(el.labels?.[0]?.textContent) || clean(textOf(el)) || clean(el.title);
  };
  const shown = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden' && !el.closest('[aria-hidden="true"]');
  const named = (name, got) => name === undefined || (typeof name === 'string' ? got === name : name.test(got));
  const all = (role, name, root, id) =>
    [...(root ?? document).querySelectorAll(id === undefined ? '*' : '[data-testid=' + JSON.stringify(id) + ']')].filter(
      (el) => id !== undefined || (roleOf(el) === role && shown(el) && named(name, nameOf(el))));
  return { all, first: (...args) => all(...args)[0] ?? null };
})()`;
