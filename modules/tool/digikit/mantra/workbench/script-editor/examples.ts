// oxlint-disable-next-line typescript/triple-slash-reference -- a program with another tsconfig needs this type too
/// <reference path="./inline.d.ts" />
import wander from '../../generators/wander/generate.gen?raw';

const SIMPLE = `// Picks which of your trigs play.
param keep 0..100 = 75;
param loop 1..8 = 4;

fn generate(ctx: ctx) -> bools {
  // the random numbers repeat after "loop" passes
  let rng = ctx.random(ctx.pass % loop);
  let play = ctx.none();
  for s in 0..ctx.length {
    play[s] = ctx.trigs[s] && rng.int(100) < keep;
  }
  return play;
}
`;

/** The scripts that the user can start from. The first one is in the editor when the page opens. */
export const EXAMPLES = [
  { name: 'Simple', text: SIMPLE },
  { name: 'Wander', text: wander },
] as const;
