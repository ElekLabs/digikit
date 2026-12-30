/** The item at `index` of a list a test has just built; a missing one fails the test with its position. */
export function at<T>(list: ArrayLike<T>, index: number): T {
  const item = list[index];
  if (item === undefined) throw new Error(`expected an item at ${index}, the list has ${list.length}`);
  return item;
}
