/** A compiled program before it is written as a file: its words, and what the worst case of a run needs to know about them. */
export interface CompiledFn {
  nparams: number;
  nregs: number;
  code: number[];
  /** the words from `start` to `end` inclusive run at most `turns` times */
  loops: { start: number; end: number; turns: number }[];
  /** the word at `at` calls function `callee` */
  calls: { at: number; callee: number }[];
  /** the word at `at` makes a list of at most `items` items; NONE, whose list has the track's length, is not named */
  lists: { at: number; items: number }[];
}

export interface Compiled {
  params: { name: string; min: number; max: number; def: number }[];
  consts: number[];
  fns: CompiledFn[];
  entry: number;
}
