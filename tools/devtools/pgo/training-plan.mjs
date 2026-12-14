// The workload of a training on this machine: which processes run on which inputs. The workload lists are tests/scenarios/pgo-train.json; what they
// need here (the private ready inputs, the one-sample DT2 card, the replay fixtures, the fast-tier region lists of each firmware, the scenario files as
// JSON) is resolved by tools/emulator/pgo_workload.py, which prints one JSON plan and runs nothing.
//   kind 'app'      the desktop app runs `--pgo-train`: `env`, `expectedFrames`
//   kind 'coupled'  one `coupled-run` process per item: `{ label, device, inputArgs, scenarios, names, seconds, env }`
// Every plan has `inputs` ({ scenarios, ready, regions, workload }: what the record keeps that the key does not cover), `record` (fields only the
// plan knows), `workloadText`, and for `both` `fixtures` (the records of the replay fixtures). The app plan comes without its workload name: this class
// adds APP_WORKLOAD (training-targets.mjs, the one owner of the name).
import { APP_WORKLOAD } from './training-targets.mjs';

export class TrainingPlan {
  #run;

  /** @param {{ run: (argv: string[]) => { status: number | null, stdout: string, stderr?: string } }} options  `run`: a command in the repository */
  constructor({ run }) {
    this.#run = run;
  }

  /**
   * @param {string} device dn2, dt2 or both
   * @param {{ gen: string, gen2?: string }} cores the generated cores of the target (a stale one is refused by the plan)
   * @param {{ dn2?: string, dt2?: string }} [fixtures] directories of the replay fixtures of `both` (default out/fixtures/runtime/<dev>)
   * @returns {any} the plan
   */
  load(device, cores, fixtures = {}) {
    const argv = [
      'uv', 'run', 'python', '-m', 'tools.emulator.pgo_workload', 'plan', '--device', device, '--gen', cores.gen,
      ...(cores.gen2 ? ['--gen2', cores.gen2] : []),
      ...(fixtures.dn2 ? ['--fixture-dn2', fixtures.dn2] : []),
      ...(fixtures.dt2 ? ['--fixture-dt2', fixtures.dt2] : []),
    ]; // prettier-ignore
    const done = this.#run(argv);
    if (done.status !== 0) {
      const why = (done.stderr || done.stdout || '').trim().split('\n').slice(-12).join('\n');
      throw new Error(`cannot plan the ${device} training:\n${why}`);
    }
    const plan = JSON.parse(done.stdout.trim().split('\n').pop());
    if (plan.kind !== 'app') return plan;
    return {
      ...plan,
      inputs: { ...plan.inputs, workload: [APP_WORKLOAD, plan.expectedFrames] },
      workloadText: `${APP_WORKLOAD} --pgo-train`,
    };
  }
}
