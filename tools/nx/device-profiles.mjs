// Writes dist/bytes/images-<stem>-profile.sha256 for every device file: the digest of each table of devices/<stem>.toml but its patch sets
// (device-tables.mjs `profileDigest`; the sets have their own digests, device-images.mjs). A narrow device key holds the profiles of all devices (the
// registry loads them all) and the images of its own device only, so the digests are written here, from the device files, and not by an image target.
import { readdirSync, readFileSync, rmSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deviceStems } from './device-files.mjs';
import { profileDigest } from './device-tables.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const bytes = join(root, 'dist/bytes');
mkdirSync(bytes, { recursive: true });
for (const name of readdirSync(bytes)) if (/^images-.*-profile\.sha256$/.test(name)) rmSync(join(bytes, name));
for (const stem of deviceStems(root))
  writeFileSync(
    join(bytes, `images-${stem}-profile.sha256`),
    `${profileDigest(readFileSync(join(root, `devices/${stem}.toml`), 'utf8'))}\n`,
  );
