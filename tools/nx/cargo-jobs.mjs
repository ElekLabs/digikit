// Prints the compile-job cap of one cargo build (resources.mjs `compileJobs`) for shell commands that start cargo through Python.
import { compileJobs } from './resources.mjs';

// A string: console.log colours a number under FORCE_COLOR (nx sets it) and cargo cannot parse the escape codes.
console.log(String(process.env.CARGO_BUILD_JOBS ?? compileJobs()));
