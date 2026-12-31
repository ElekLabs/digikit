// Builds `dsp-motion`, which runs the DSP test files of the modules, into dist/bin/dsp-motion with dist/bytes/dsp-motion.sha256
// (the cache key of the tasks that run it), and writes the SHARC core libraries it loads to dist/dsp-motion/cores.json.
// `--no-cores` builds the program alone, for judging recordings, which needs no core (and no firmware).
import { copyFileSync, mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { sha256File } from './digest.mjs';
import { ROOT, generatedDir, targetDir } from './rust-env.mjs';

const run = (command, args, env) => {
  const done = spawnSync(command, args, { stdio: 'inherit', env, cwd: ROOT });
  if (done.status !== 0) process.exit(done.status ?? 1);
};

const env = { ...process.env };
const target = env.CARGO_TARGET_DIR
  ? isAbsolute(env.CARGO_TARGET_DIR)
    ? env.CARGO_TARGET_DIR
    : join(ROOT, env.CARGO_TARGET_DIR)
  : targetDir(generatedDir(env));
env.CARGO_TARGET_DIR = target;

const cargo = ['cargo', 'build', '--release', '-p', 'dsp-quality', '--bin', 'dsp-motion', '--locked', '--offline'];
run('node', [join(ROOT, 'tools/nx/rust-env.mjs'), '--', ...cargo], env);
if (!process.argv.includes('--no-cores')) {
  mkdirSync(join(ROOT, 'dist', 'dsp-motion'), { recursive: true });
  const cores = join(ROOT, 'dist', 'dsp-motion', 'cores.json');
  run('uv', ['run', 'python', '-m', 'tools.devtools.verify_build', 'cores', '--env-out', cores], process.env);
}

// copy, then rename: a running process keeps the old file
const bin = join(ROOT, 'dist', 'bin');
mkdirSync(bin, { recursive: true });
mkdirSync(join(ROOT, 'dist', 'bytes'), { recursive: true });
const tmp = join(bin, `dsp-motion.${process.pid}.tmp`);
copyFileSync(join(target, 'release', 'dsp-motion'), tmp);
renameSync(tmp, join(bin, 'dsp-motion'));
const hash = sha256File(join(bin, 'dsp-motion'));
writeFileSync(join(ROOT, 'dist', 'bytes', 'dsp-motion.sha256'), `${hash}\n`);
console.log(`dist/bin/dsp-motion ${hash}`);
