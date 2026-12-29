/** A short list stays flat; a long one is grouped by the parameter's page, in the order the pages first come. */
export function parameterGroups<T extends { page: string }>(
  parameters: readonly T[],
): { page?: string; parameters: readonly T[] }[] {
  if (parameters.length <= 5) return [{ parameters }];
  const pages = new Map<string, T[]>();
  for (const parameter of parameters) {
    const page = pages.get(parameter.page);
    if (page) page.push(parameter);
    else pages.set(parameter.page, [parameter]);
  }
  return [...pages].map(([page, grouped]) => ({ page, parameters: grouped }));
}
