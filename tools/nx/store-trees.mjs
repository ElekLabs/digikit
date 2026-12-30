// Which core objects the objects store holds (docs/LAYOUT.md "The objects store"): the ones of these trees. CI builds them
// (ci-objects.mjs) and the readers of the store ask for them; an object outside them (a test fixture's) is a local build that the store never
// holds. The Rust side of the same rule is patchkit `is_core_object`. No imports: the toolchain image loads this file.
export const STORE_TREES = ['runtime', 'services'];

/** Whether the store holds the object at this repository-relative path. */
export const inObjectsStore = (path) => STORE_TREES.some((tree) => path.startsWith(`${tree}/`));
