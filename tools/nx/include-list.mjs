// `node tools/nx/include-list.mjs stock|fxDn2|fxDt2`: the include list of one Vitest project (tests/regression/vitest.include.ts) as JSON.
// A runtime input of the gate project that runs it (packages/emulator/tests/firmware: stock, fx-dn2, fx-dt2): its key follows its own list and no other.
import { include } from '../../tests/regression/vitest.include.ts';

const name = process.argv[2];
if (!(name in include)) throw new Error(`include-list: no list ${name}; one of ${Object.keys(include).join(', ')}`);
console.log(JSON.stringify(include[name]));
