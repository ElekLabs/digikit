// Whether a `dependentTasksOutputFiles` pattern can name a file a task declares as an output (both are path globs).
// `**` matches zero or more segments, a `*` segment matches one. An output that runs out first is a directory: the pattern then names something below it,
// which is answered 'below' so the caller can check it against the files the producer writes there. Returns false, true or 'below'.
import { matchesGlob } from 'node:path';

export const overlap = (pattern, output) => {
  const [x, y] = [pattern.split('/'), output.split('/')];
  // an output whose last segment has an extension or a glob names files; any other is a directory
  const directory = !/[.*?[{]/.test(y.at(-1));
  const seen = new Map();
  const go = (i, j) => {
    const key = `${i},${j}`;
    if (seen.has(key)) return seen.get(key);
    seen.set(key, false);
    let result = false;
    if (i === x.length && j === y.length) result = true;
    else if (x[i] === '**') result = go(i + 1, j) || (j < y.length && go(i, j + 1));
    else if (y[j] === '**') result = go(i, j + 1) || (i < x.length && go(i + 1, j));
    else if (j === y.length) result = directory ? 'below' : false;
    else if (i < x.length && (matchesGlob(x[i], y[j]) || matchesGlob(y[j], x[i]))) result = go(i + 1, j + 1);
    seen.set(key, result);
    return result;
  };
  return go(0, 0);
};
