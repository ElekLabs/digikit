// Whether a `dependentTasksOutputFiles` pattern can name a file a task declares as an output (both are path globs).
// `**` matches zero or more segments, a `*` segment matches one. An output that runs out first is a directory: the pattern then names something below it,
// which is answered 'below' so the caller can check it against the files the producer writes there. Returns false, true or 'below'.
import { matchesGlob } from './glob.mjs';

// Two segments that both hold `*` (`images-*-set-emulator.sha256`, `images-dn2-set-*.sha256`) name a common file when some string fits both: the
// `*` of either side takes any run of characters of the other. Segments with other glob syntax are left to `matchesGlob`.
const starsOverlap = (a, b) => {
  const seen = new Map();
  const go = (i, j) => {
    const key = `${i},${j}`;
    if (seen.has(key)) return seen.get(key);
    seen.set(key, false);
    let result;
    if (i === a.length && j === b.length) result = true;
    else if (a[i] === '*') result = go(i + 1, j) ? true : j < b.length && go(i, j + 1);
    else if (b[j] === '*') result = go(i, j + 1) ? true : i < a.length && go(i + 1, j);
    else result = i < a.length && j < b.length && a[i] === b[j] && go(i + 1, j + 1);
    seen.set(key, result);
    return result;
  };
  return go(0, 0);
};
const segmentsOverlap = (a, b) => matchesGlob(a, b) || matchesGlob(b, a) || starsOverlap(a, b);

// The device targets share most of their patterns and outputs: each pair is matched once.
const answered = new Map();
export const overlap = (pattern, output) => {
  const key = `${pattern}\n${output}`;
  if (!answered.has(key)) answered.set(key, match(pattern, output));
  return answered.get(key);
};
const match = (pattern, output) => {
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
    else if (i < x.length && segmentsOverlap(x[i], y[j])) result = go(i + 1, j + 1);
    seen.set(key, result);
    return result;
  };
  return go(0, 0);
};
