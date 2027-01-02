// The host player of the peer voice: tests/voice-host.c with src/voice/peer/shot.c, compiled with the sanitizers.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { C_SANITIZE_FLAGS } from '@digi/test-support/c-harness';

const module = path.join(import.meta.dirname, '..');

/** Build the player into `directory` and return its path. It plays the script it reads on stdin. */
export function buildVoiceHost(directory: string): string {
  const binary = path.join(directory, 'voice-host');
  execFileSync('cc', [
    '-std=c11',
    '-fno-strict-aliasing',
    '-Wall',
    '-Wextra',
    '-Werror',
    ...C_SANITIZE_FLAGS,
    '-I',
    path.join(module, '../../../../sdk/include'),
    '-I',
    path.join(module, 'src'),
    path.join(module, 'tests/voice-host.c'),
    path.join(module, 'src/voice/peer/shot.c'),
    '-o',
    binary,
  ]);
  return binary;
}
