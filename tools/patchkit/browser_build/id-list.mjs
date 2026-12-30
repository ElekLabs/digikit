// The committed ids of a module's declaration tables, beside its module.toml (patchkit's `ID_LIST`).
const ID_LIST = 'declared_ids.txt';

/** The files that a pack gets: the built `objects` and, when the package's `files` have one, the id list that the pack holds against the tables. */
export function withIdList(files, objects) {
  const list = files[ID_LIST];
  return list ? { ...objects, [ID_LIST]: new TextDecoder().decode(list) } : objects;
}
