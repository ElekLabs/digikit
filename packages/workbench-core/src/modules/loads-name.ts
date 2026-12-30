/** LOADS keeps 27 characters of a file name at most. */
const NAME_MAX = 27;
/** The file name of `path` as LOADS gives it. A name from LOADS stays as it is, so compare both sides through this. */
export const loadsName = (path: string): string => path.slice(path.lastIndexOf('/') + 1).slice(0, NAME_MAX);
