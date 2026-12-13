Test fixture: `test/local-count-user` with the one key `POISON_KEY` (0xdeadbeef), at which the owner of the test service `local-count` indexes out of bounds on purpose. Loaded with the service
on a device, the panic is the real path of a bug in service code (the file is built with `-Cpanic=immediate-abort`: a `trap #7`), which the runtime must turn into its panic record and
safe mode on the next boot (`runtime/core/tests/diag/service-panic.device.test.ts`).
