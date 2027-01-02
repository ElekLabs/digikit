// What may sit in the always loaded part: the decision over who uses each export that the system package serves. The package holds what
// mostly everything shares, so an export needs users of more than one kind, the DIGIKIT menu, or the package's own code
// (package-callers.ts); anything else is linked into the
// module that uses it (sdk/src) or stands in the list of exceptions with its reason (config/package-users.toml). Pure: the names, the
// users and the exceptions are given (tools/nx/package-users.mjs reads them).

/** The owner name of the DIGIKIT menu, which is part of the package. */
export const MENU = 'menu';
/** The owner name of the system package's own code: it calls the export, so the code is there whoever else does. */
export const PACKAGE = 'package';

export interface UserException {
  reason: string;
  names: string[];
}

export interface PackageUse {
  /** The names of the imports that the system package serves. */
  exports: string[];
  /** Export name to its users: `menu`, `package`, or `kind/...` (`machine/author/name`, `service/lfo`). */
  users: ReadonlyMap<string, readonly string[]>;
  exceptions: UserException[];
}

/** Is an export with these users shared: the menu or the package calls it, or users of at least two kinds do. */
export function isShared(users: readonly string[]): boolean {
  return users.includes(MENU) || users.includes(PACKAGE) || new Set(users.map((u) => u.split('/')[0])).size > 1;
}

/** What the package holds against the rule, as messages; none when every export is shared or excepted and every exception is needed. */
export function packageUseProblems({ exports, users, exceptions }: PackageUse): string[] {
  const out: string[] = [];
  const known = new Set(exports);
  const excepted = new Set<string>();
  for (const { reason, names } of exceptions) {
    if (!reason.trim()) out.push(`an exception without a reason: ${names.join(', ')}`);
    for (const name of names) {
      if (excepted.has(name)) out.push(`${name}: excepted twice`);
      excepted.add(name);
      if (!known.has(name)) out.push(`${name}: excepted, but the package serves no such import; drop it`);
      else if (isShared(users.get(name) ?? [])) out.push(`${name}: excepted, but it is shared now; drop the exception`);
    }
  }
  for (const name of exports) {
    const of = users.get(name) ?? [];
    if (excepted.has(name) || isShared(of)) continue;
    const who = of.length ? `only ${of.join(', ')}` : 'no module or service';
    out.push(
      `${name}: the system package serves it to ${who}. Link it from sdk/src into the modules that use it, or except it with a reason`,
    );
  }
  return out;
}
