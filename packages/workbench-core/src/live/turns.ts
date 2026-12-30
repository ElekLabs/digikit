// Work that must not overlap, run in the order it was asked for. A failure is its caller's and does not stop the ones behind it.
export function createTurns() {
  let tail: Promise<unknown> = Promise.resolve();
  return <T>(work: () => Promise<T>): Promise<T> => {
    const result = tail.then(work);
    tail = result.catch(() => {});
    return result;
  };
}
