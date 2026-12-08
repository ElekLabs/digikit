// The part of the package that runs in a browser worker: the glyph JSON of a module build from the files of its tree. No file system, no canvas.
export { glyphJsonOf } from './json.ts';
export { memorySource, type FileTree } from './memory-source.ts';
