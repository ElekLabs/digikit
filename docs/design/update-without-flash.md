# Update digikit without a flash

Status: agreed with Em 2026-12-30, being built. Read from the code; the emulator run of a 0.21.8 package on a 0.21.7 core was made by hand.

**Problem.** digikit is a small flashed core and a system package on the card. The core and the package already have a versioned boundary: a newer package runs on an older core as long as that core has every function the package needs. But the Workbench compares versions with the ones the CORE reports. So each new version number asks for a flash, also when the flashed part did not change.

**Rule.** The core and the package have a versioned boundary, the resident table, and stage 1 checks it at boot: the same major, and a minor at least the one the package was built against. The host runs the same function. An update needs a flash when:

- that check fails for the core on the device; or
- the core's **revision** is lower than the package needs. The revision says what the table cannot: a change of a patched site, a hook or a flashed table that the package relies on. It rises with each such change, so two cores of one version are told apart.

The oldest core known in use is commit f571a1c591 (0.21.7). On the emulator its image runs today's package and services: debug, remote, freqshift, fx and project load, with no fault, although ef3aadb645 (same version) has since changed the service ABI that a core reports. That change is on the package's side of the boundary only; nothing flashed changed, and the table is 5.13 on both.

A core without the identity record (up to 0.21.7) reports neither. Its table comes from a list of releases in the rule; a release that is not in the list needs a flash. There is no flash floor by version: the list and the revision say the same, and one list is enough. There is no "offered" flash: nothing needs it yet.

The table version and the revision that a package needs travel in its envelope, so the tool that installs it decides by the package. An unknown core, or a package without them, needs a flash.

**Parts**

| Owner | What |
| --- | --- |
| install plan (`patchkit-module` syspkg/install_plan.rs) | the one rule; used by the Workbench on the desktop and in the browser and by the command line |
| system package | its identity (version, service ABI, table version) at the end of a MODULES reply, asked for with bit 2 of the request's flags. An older package ignores the bit: then INFO holds, since both were installed together. It is not a command of its own because the 6-bit command space is full |
| package envelope | what the package needs: the table version and, per device, the revision |
| resident core | one record, `DKRT_IDENTITY` (version, service ABI, revision, table version), read from memory and never folded into code. INFO ends with revision and table (capability `CORE_IDENTITY`). Cores in the field do not have it and need no flash for it |
| `sdk/decl/runtime.toml` | per device: the revision, and the hashes of the flashed inputs and images |
| host: one `deviceRuntime()` | the version and ABI that modules and services are judged by: the package's. Replaces the comparisons in host-library, transfer-backend, build-view, live-modules and boot-monitor |

**A change of the flashed part cannot be forgotten.** The build compares two hashes with the recorded ones: of the inputs (every machine), and of the sites that the patch writes in each stock image (where the firmware is). When one differs, the build fails until the change is declared:

| Declared | Meaning | What a user sees |
| --- | --- | --- |
| `needed` | the revision rises; older cores cannot run the package | a flash is needed |
| `silent`, with a reason | the package runs on an older core | nothing |

Nothing declared: the build fails. A second check builds the runtime once as another release and compares everything outside the record. `silent` is to be proven by a test that boots the oldest core with today's package (**not built yet**).

**Order of an update.** Read the old package and keep a copy on the computer; services, then package, each verified; one restart. A break in between leaves the old package with some new services: these are refused, and running the update again completes it. If the new package does not start, the core still answers; the Workbench offers to put the old package and services back.

**Tests.** The rule over a table of core and package versions (unit). On the emulator: an image with the core of the floor and the package of today, all modules selected before are selected and loaded after; the same with a break after the first service. This pair runs in the device gate when the flashed part, the package's boundary or the floor changes.

**Not covered.** A package that needs a new function of the core still needs a flash; the "one flash" step of the plan makes these rare.
