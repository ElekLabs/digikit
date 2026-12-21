import fs from 'node:fs';
import path from 'node:path';
import type { Device } from '@digi/test-support';
import { patchkit } from './patchkit.ts';
import { servicesSidecar } from './service-files.ts';
import type { SynthSpec } from './synth.ts';

/** The TOML text of SPEC. */
export function synthToml(spec: SynthSpec): string {
  const lines = [`name = ${JSON.stringify(spec.name)}`];
  for (const key of ['pad', 'bss', 'machines', 'params', 'pages'] as const)
    if (spec[key]) lines.push(`${key} = ${spec[key]}`);
  if (spec.fill !== undefined) lines.push(`fill = ${spec.fill}`);
  if (spec.voiceClaim !== undefined) lines.push(`voice_claim = ${spec.voiceClaim}`);
  if (spec.oversize) lines.push('oversize = true');
  if (spec.dsp) {
    lines.push('[dsp]', `image = ${spec.dsp.image}`);
    if (spec.dsp.bss) lines.push(`bss = ${spec.dsp.bss}`);
    if (spec.dsp.align) lines.push(`align = ${spec.dsp.align}`);
    for (const v of spec.dsp.voices ?? []) {
      lines.push('[[dsp.voice]]');
      if (v.type !== undefined) lines.push(`type = ${v.type}`);
      if (v.machine !== undefined) lines.push(`machine = ${JSON.stringify(v.machine)}`);
      if (v.stateBytes) lines.push(`state_bytes = ${v.stateBytes}`);
      if (v.voices) lines.push(`voices = ${v.voices}`);
    }
  }
  return `${lines.join('\n')}\n`;
}

/** Pack SPEC for DEVICE into DIR/FILE (default: the spec's name with `/` as `-`); returns the path. */
export async function packSynth(device: Device, spec: SynthSpec, dir: string, file?: string): Promise<string> {
  fs.mkdirSync(dir, { recursive: true });
  const out = path.join(dir, file ?? `${spec.name.replace(/\//g, '-')}.dkm`);
  const toml = `${out}.toml`;
  fs.writeFileSync(toml, synthToml(spec));
  await patchkit(['synth-dkm', toml, '--device', device, '-o', out]);
  // the answer the Nx pack target writes for a shipped module (`neededServices` reads it); this module is packed here, so the live patchkit gives it
  fs.writeFileSync(servicesSidecar(out), (await patchkit(['services', '--device', device, out])).stdout);
  return out;
}
