/**
 * The rows of the DIGIKIT root in order (`runtime/core/menu-list/src/root.rs`; safe mode puts a SAFE row above them, which no walk here meets): the fixed rows, then one for each loaded
 * module that has a page, by name. The root is a view of our own, not a stock menu: no state that can be read names its rows or its cursor, so a walk to a row finds it by its text here.
 */
const FIXED_ROWS = ['ABOUT', 'HEALTH', 'MEMORY', 'MODULES', 'SHORTCUTS'];

/** The order of the module rows: by name, the case of letters aside, equal names in load order. */
const byName = (a: string, b: string): number => {
  const [x, y] = [a.toUpperCase(), b.toUpperCase()];
  return x < y ? -1 : x > y ? 1 : 0;
};

/** The place of the row `row` from the top. `moduleRows`: the texts of the module rows that the loaded modules publish, in load order. */
export function digikitRowIndex(row: string, moduleRows: readonly string[] = []): number {
  const rows = [...FIXED_ROWS, ...moduleRows.toSorted(byName)];
  const at = rows.indexOf(row);
  if (at < 0) throw new Error(`the DIGIKIT root has no row ${row}: ${rows.join(', ')}`);
  return at;
}
