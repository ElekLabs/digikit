/** One parameter of a function or function pointer: `name` is absent for an unnamed one, `type` is the declaration without the name. */
export interface Param {
  name: string | undefined;
  type: string;
}

/** What a call looks like: the return type and the parameters. Shared by functions, function-pointer members and function typedefs. */
export interface Callable {
  returnType: string;
  params: Param[];
}
