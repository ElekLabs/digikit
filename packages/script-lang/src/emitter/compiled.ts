/** A compiled program before file writing: its words, and data for the worst case. */
export interface CompiledFn {
  nparams: number;
  nregs: number;
  code: number[];
  /** the words from `start` to `end` inclusive run at most `turns` times */
  loops: { start: number; end: number; turns: number }[];
  /** the word at `at` calls function `callee` */
  calls: { at: number; callee: number }[];
  /** the word at `at` makes a list of at most `items` items; NONE (track-length list) is not listed */
  lists: { at: number; items: number }[];
}

export interface Compiled {
  params: { name: string; min: number; max: number; def: number }[];
  consts: number[];
  fns: CompiledFn[];
  entry: number;
}
