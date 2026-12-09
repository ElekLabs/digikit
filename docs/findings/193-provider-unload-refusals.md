# Unloading a provider while dependents are loaded (2026-12-08)

Question: is the unload, stop or replace of a service refused (or its consumers taken down first) on every path, now that `fx` needs `machines`? **[V]** by the tests named below (host assembly and unit level); no device run.

The rule in the code is not "refuse": the manager takes a service's live consumers down first, in order, after asking every package of that closure `can_stop`, and the live job never unloads a service file alone. A content module (`.dkm`) provides no service (provider records exist for `.dks` files only), so no module is itself a provider.

| Path | Where it is decided | Proof |
| --- | --- | --- |
| Live UNLOAD or LOAD of a service file (daemon RPC, workbench `transfer`, runtime menu, `dkrt_live`: all end in `Job::queue`) | `reload/job.rs:210` answers `E_FORMAT`, nothing queued | `reload/tests/commands.rs` (`a_service_cannot_load_or_unload...`); `manager_assembly_tests.rs` (`the_live_job_reloads_a_service_file...`); fx and machines files: `unloading_machines_takes_fx_and_its_effect_down_first...` |
| Take-down of a service inside the manager (a failed load, a failed DSP part, a reload) | `lifecycle/src/graph/take_down.rs` (`take_down_order`, `reload_order`: consumers first, transitively); `manager/take_down.rs:23` asks `can_stop` of the whole closure before touching anything | `manager/tests/take_down.rs` (`unloading_a_service_takes_its_consumers_down_first`, `a_service_that_cannot_stop_refuses_the_unload_and_nothing_is_touched`); fx -> machines order: `unloading_machines_takes_fx_and_its_effect_down_first...` |
| Reload of a service, same version | consumers go down and come back (`manager/reload.rs`); generic and `can_stop` refusals in `reload/refusal.rs` | `manager_assembly_tests.rs` (`the_live_job_reloads_a_service_file_with_its_consumer...`), `lfo_closure_reload.rs` |
| Reload with a new file that breaks a dependent (dropped key or export `E_RELOAD_KEYS`; need no longer met `E_MISSING`/`E_CONTRACT`; MINOR bump) | `loader/provider_reload.rs` `provider_rules` / `provider_needs`, run at the check step before anything is changed | `loader/tests/provider_reload.rs` (`a_service_check_refuses_a_dropped_export_another_name_a_new_major...`) |
| Unload of a content module with a service it uses | `Rt::unload` -> `take_down_closure` takes the module and its consumers only; the services it needs stay up (no orphan take-down) | `reload/tests/unload.rs`, `manager/tests/take_down.rs` |
| Boot, provider missing or refused, dependent present (card file removed, file refused) | `bring_up`: the dependent is refused with `E_MISSING` and its hash; nothing binds | `manager/tests/bring_up.rs` (`boot_continues_past_a_failure_and_refuses_the_consumers...`), `loader/tests/plan.rs` (`no_search_without_an_unmet_need_and_a_failed_provider_refuses_its_dependents...`) |
| fx unload removes its glyph entries | `fx.rs` `detach` -> `fxpage::remove` -> `glyph::forget` for every code of the page | `services/fx/tests/contract.rs` `an_effect_unload_takes_its_glyphs_back_from_the_machines_service` (added); unit `glyph/tests.rs` |

Gaps found: none in the code. Two proofs were missing and are added: the real fx and machines files in one graph (order of the take-down, E_FORMAT for both files), and the glyph take-back on an effect's unload (the earlier test covered `forget` alone, not that `detach` calls it).

Open **[O]**: the real manifest returns empty resource pools (finding in the skill, RC3), so no refusal comes from pools; a service's `can_stop` answers for itself only (it names no consumer).
