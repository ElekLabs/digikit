const part = /^[a-z0-9_][a-z0-9_-]*$/;

/** A module id in `author/name` form: two parts of lowercase letters, digits, `-` and `_`, none empty or starting with `-`. As the host's check. */
export function validModuleId(id: string): boolean {
  const at = id.indexOf('/');
  return at >= 0 && part.test(id.slice(0, at)) && part.test(id.slice(at + 1));
}
