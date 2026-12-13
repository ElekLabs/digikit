// Prints the compile-job cap of one cargo build (resources.mjs `compileJobs`) for shell commands that start cargo through Python.
import { compileJobs } from './resources.mjs';

console.log(process.env.CARGO_BUILD_JOBS ?? compileJobs());
