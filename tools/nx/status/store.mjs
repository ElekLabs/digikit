// The sample log `out/status/samples.jsonl`: appended one line per sample, rotated to `samples.jsonl.1` at about
// ROTATE_BYTES, and read back from its tail so a restart reloads the last four hours (the buffer of the server).
import fs from 'node:fs';
import path from 'node:path';

export const ROTATE_BYTES = 50 * 1024 * 1024;
const TAIL_BYTES = 40 * 1024 * 1024;

export class SampleStore {
  #file;
  #max;

  constructor(dir, maxBytes = ROTATE_BYTES) {
    this.#file = path.join(dir, 'samples.jsonl');
    this.#max = maxBytes;
    fs.mkdirSync(dir, { recursive: true });
  }

  append(sample) {
    try {
      if (fs.existsSync(this.#file) && fs.statSync(this.#file).size >= this.#max)
        fs.renameSync(this.#file, `${this.#file}.1`);
      fs.appendFileSync(this.#file, `${JSON.stringify(sample)}\n`);
    } catch {
      // history on disk is a convenience: a full disk must not stop the live view
    }
  }

  // Samples with `at >= sinceMs`, oldest first. A torn line (a killed writer) and the cut first line of the tail are skipped.
  load(sinceMs) {
    const out = [];
    for (const file of [`${this.#file}.1`, this.#file]) {
      let text;
      try {
        const { size } = fs.statSync(file);
        const fd = fs.openSync(file, 'r');
        const length = Math.min(size, TAIL_BYTES);
        const buf = Buffer.alloc(length);
        fs.readSync(fd, buf, 0, length, size - length);
        fs.closeSync(fd);
        text = buf.toString('utf8');
        if (size > length) text = text.slice(text.indexOf('\n') + 1);
      } catch {
        continue;
      }
      for (const line of text.split('\n')) {
        try {
          const s = JSON.parse(line);
          if (s.at >= sinceMs) out.push(s);
        } catch {
          // torn line
        }
      }
    }
    return out.toSorted((a, b) => a.at - b.at);
  }
}
