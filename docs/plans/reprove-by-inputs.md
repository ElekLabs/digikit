# Re-prove after main moves by Nx inputs

Status: dropped, 2026-12-30. The re-proof (`gate --explain --reprove-from`) is removed. When main moves after a passed device gate, the passed tests count: merge main, CI and the merge queue check the result, and device tests run again only when the merge had conflicts ([testing](../TESTING.md) "After main moves").
