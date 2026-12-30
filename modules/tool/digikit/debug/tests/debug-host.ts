/** The sources of the host build of the module: its C over fakes of the runtime (`debug-host.c`) and of the sampler's device. */
const MOD = 'modules/tool/digikit/debug';
const SRC = `${MOD}/src/c`;

export const debugSources = () => [
  `${MOD}/tests/debug-host.c`,
  `${MOD}/tests/sampler-fake.c`,
  ...['heap-monitor.c', 'view-observer.c', 'parameter-observer.c'].map((file) => `${SRC}/${file}`),
  ...['sampler.c', 'pit1.c', 'sample-bank.c'].map((file) => `${SRC}/sampler/${file}`),
];
