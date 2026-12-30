import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import remarkParse from 'remark-parse';
import remarkValidateLinks from 'remark-validate-links';
import { unified } from 'unified';
import { engine } from 'unified-engine';

/** A relative link that does not resolve to a page or a heading. */
export interface BrokenLink {
  file: string;
  message: string;
}

/**
 * Runs `remark-validate-links` over the `.md` files under a folder through `unified-engine` (the engine is what lets it check headings of other files): every
 * relative link must reach an existing file and, with a `#`, a heading in it.
 */
export function checkLinks(dir: string): Promise<BrokenLink[]> {
  return new Promise((resolve, reject) => {
    engine(
      {
        cwd: dir,
        files: ['.'],
        extensions: ['md'],
        processor: unified(),
        // The engine's plugin typing does not accept plugins with typed options.
        plugins: [remarkParse, [remarkValidateLinks, { repository: false }]] as never,
        out: false,
        output: false,
        silent: true,
        quiet: true,
        rcName: '',
        packageField: '',
        ignoreName: '',
      },
      (error, _code, context) => {
        if (error || !context) return reject(error ?? new Error('no result'));
        resolve(
          context.files.flatMap((f) =>
            f.messages.map((m) => ({
              file: (path.isAbsolute(f.path) ? path.relative(dir, f.path) : f.path).split(path.sep).join('/'),
              message: m.reason,
            })),
          ),
        );
      },
    );
  });
}

/** Validates in-memory files by writing them to a scratch folder first (the library reads the neighbouring files from disk). */
export async function checkSiteLinks(files: ReadonlyMap<string, string>): Promise<BrokenLink[]> {
  const dir = mkdtempSync(path.join(tmpdir(), 'sdkdocs-links-'));
  try {
    for (const [rel, content] of files) {
      mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      writeFileSync(path.join(dir, rel), content);
    }
    return await checkLinks(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
