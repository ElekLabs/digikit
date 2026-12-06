/** Discrete Fourier transform of any length (radix 2, or Bluestein's chirp for the others). `inverse` is unscaled. */
export function fft(re: readonly number[], im: readonly number[], inverse = false): [number[], number[]] {
  const n = re.length;
  if (n <= 1) return [[...re], [...im]];
  if ((n & (n - 1)) === 0) return radix2(re, im, inverse);
  const sign = inverse ? 1 : -1;
  let m = 1;
  while (m < 2 * n - 1) m <<= 1;
  // chirp w[k] = exp(sign i pi k^2 / n); k^2 is reduced modulo 2n to keep the angle small
  const wr = Array.from<number>({ length: n });
  const wi = Array.from<number>({ length: n });
  for (let k = 0; k < n; k++) {
    const a = (sign * Math.PI * ((k * k) % (2 * n))) / n;
    wr[k] = Math.cos(a);
    wi[k] = Math.sin(a);
  }
  const ar = Array.from<number>({ length: m }).fill(0);
  const ai = Array.from<number>({ length: m }).fill(0);
  const br = Array.from<number>({ length: m }).fill(0);
  const bi = Array.from<number>({ length: m }).fill(0);
  for (let k = 0; k < n; k++) {
    ar[k] = re[k]! * wr[k]! - im[k]! * wi[k]!;
    ai[k] = re[k]! * wi[k]! + im[k]! * wr[k]!;
  }
  br[0] = wr[0]!;
  bi[0] = -wi[0]!;
  for (let k = 1; k < n; k++) {
    br[k] = br[m - k] = wr[k]!;
    bi[k] = bi[m - k] = -wi[k]!;
  }
  const [fr, fi] = radix2(ar, ai, false);
  const [gr, gi] = radix2(br, bi, false);
  const pr = fr.map((v, i) => v * gr[i]! - fi[i]! * gi[i]!);
  const pi = fr.map((v, i) => v * gi[i]! + fi[i]! * gr[i]!);
  const [cr, ci] = radix2(pr, pi, true);
  const outR = Array.from<number>({ length: n });
  const outI = Array.from<number>({ length: n });
  for (let k = 0; k < n; k++) {
    const xr = cr[k]! / m;
    const xi = ci[k]! / m;
    outR[k] = xr * wr[k]! - xi * wi[k]!;
    outI[k] = xr * wi[k]! + xi * wr[k]!;
  }
  return [outR, outI];
}

function radix2(re: readonly number[], im: readonly number[], inverse: boolean): [number[], number[]] {
  const n = re.length;
  const r = [...re];
  const i = [...im];
  for (let a = 1, b = 0; a < n; a++) {
    let bit = n >> 1;
    for (; b & bit; bit >>= 1) b ^= bit;
    b ^= bit;
    if (a < b) {
      [r[a], r[b]] = [r[b]!, r[a]!];
      [i[a], i[b]] = [i[b]!, i[a]!];
    }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const ang = ((inverse ? 2 : -2) * Math.PI) / len;
    const wlr = Math.cos(ang);
    const wli = Math.sin(ang);
    for (let s = 0; s < n; s += len) {
      let cr = 1;
      let ci = 0;
      for (let k = 0; k < len / 2; k++) {
        const u = s + k;
        const v = u + len / 2;
        const tr = r[v]! * cr - i[v]! * ci;
        const ti = r[v]! * ci + i[v]! * cr;
        r[v] = r[u]! - tr;
        i[v] = i[u]! - ti;
        r[u] = r[u]! + tr;
        i[u] = i[u]! + ti;
        [cr, ci] = [cr * wlr - ci * wli, cr * wli + ci * wlr];
      }
    }
  }
  return [r, i];
}
