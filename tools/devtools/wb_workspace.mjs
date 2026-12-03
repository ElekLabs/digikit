import { readFile, realpath, stat } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import path from 'node:path';
import { readWorkspaceDocument } from '../../packages/workbench-core/src/host/workspace.ts';

/** `workspace.json`, or the `session.json` of a folder written before the rename. */
const MANIFESTS = ['workspace.json', 'session.json'];

export async function inspectWorkspace(source) {
  const picked = path.resolve(source);
  const isDirectory = (await stat(picked)).isDirectory();
  const root = await realpath(isDirectory ? picked : path.dirname(picked));
  if (!isDirectory && !MANIFESTS.includes(path.basename(picked)))
    throw new Error('Expected a workspace folder or its workspace.json.');

  async function asset(relative) {
    if (typeof relative !== 'string' || relative.split(/[\\/]/u).some((part) => !part || part === '.' || part === '..'))
      throw new Error('Invalid relative workspace asset.');
    const file = await realpath(path.join(root, relative));
    const resolved = path.relative(root, file);
    if (resolved === '..' || resolved.startsWith('..' + path.sep) || path.isAbsolute(resolved))
      throw new Error('Workspace asset escapes its folder.');
    if (!(await stat(file)).isFile()) throw new Error('Workspace asset is not a file.');
    return file;
  }

  const manifest = await asset('workspace.json').catch(() => asset('session.json'));
  // the reader of the app: `dk.workspace/3`, and the older formats migrated to it
  let document;
  try {
    document = readWorkspaceDocument(JSON.parse(await readFile(manifest, 'utf8')));
  } catch {
    throw new Error('Not a supported Workbench workspace.');
  }
  const sha = (value) => typeof value === 'string' && /^[\da-f]{64}$/iu.test(value);
  const emulator = document.emulator;
  if (
    (emulator &&
      (!sha(emulator.firmware.sha256) ||
        (emulator.firmware.imageSha256 !== null && !sha(emulator.firmware.imageSha256)))) ||
    (emulator?.card.checkpoint != null && !sha(emulator.card.checkpoint))
  )
    throw new Error('Not a supported Workbench workspace.');
  const saved = emulator?.card.checkpoint ?? null;
  const checkpoint = saved && (await asset(`card/${saved}.overlay`));
  if (
    checkpoint &&
    createHash('sha256')
      .update(await readFile(checkpoint))
      .digest('hex') !== saved
  )
    throw new Error('Saved card checkpoint failed its checksum.');
  return {
    root,
    document,
    files: {
      base: emulator ? await asset('card/base.img') : null,
      checkpoint,
      attachments: await Promise.all(
        document.attachments.map(async (entry) => ({
          ...entry,
          file: await asset(entry.path),
        })),
      ),
    },
  };
}

export async function workspaceCommand({ sub, rest, opts, fail, emit = console.log }) {
  if (sub !== 'inspect' || rest.length !== 1)
    return fail('usage: mise run wb:cli -- [--format json|text] workspace inspect FOLDER_OR_WORKSPACE_JSON');
  try {
    const workspace = await inspectWorkspace(rest[0]);
    const { document, files } = workspace;
    emit(
      opts.format === 'json'
        ? JSON.stringify(workspace)
        : [
            document.name + ' · ' + document.device.toUpperCase(),
            ...(files.base
              ? [`Card: ${files.base}`, `Checkpoint: ${files.checkpoint ?? 'imported base'}`]
              : ['Hardware only: no card']),
            ...files.attachments.map((file) => `${file.kind}: ${file.file}`),
          ].join('\n'),
    );
    return 0;
  } catch (e) {
    return fail(e.message, 1);
  }
}
