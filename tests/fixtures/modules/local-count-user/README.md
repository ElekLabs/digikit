Test fixture of the folder proof (docs/plans/extensibility.md section 7): `init` emits three records of the kind `local_count_item` with `dk_record_add`, so the module claims three of the
four units of the pool `counts` of the test service `local-count` (`tests/fixtures/services/local-count`). Its service, kind and length come from its generated `build/gen/module_ids.h` (a test service is not in the public `records.h`). The
module `local-count-user-b` is the same code with two keys: with the first loaded it is over the limit and refused naming `local-count.counts`.
