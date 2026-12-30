# Update digikit without a flash

Status: agreed with Em 2026-12-30, being built. Read from the code; the emulator run of a 0.21.8 package on a 0.21.7 core was made by hand.

**Problem.** digikit is a small flashed core and a system package on the card. The core and the package already have a versioned boundary: a newer package runs on an older core as long as that core has every function the package needs. But the Workbench compares versions with the ones the CORE reports. So each new version number asks for a flash, also when the flashed part did not change.

**Rule.** An update needs a flash only when the core on the device cannot run the new package:

- the resident table has another major, or a smaller minor than the package needs; or
- the core is older than the package's **flash floor**: the oldest core version that this package is known to work with.

An unknown core needs a flash, and so does a core of a newer minor version than the package.

The core does not report its resident table version, so the Workbench does not test the table. The build does: a new table version is always declared `needed`, which raises the floor. So a core at or above the floor has the table that the package needs.

**Parts**

| Owner | What |
| --- | --- |
| install plan (`patchkit-module` syspkg/install_plan.rs) | the one rule; used by the Workbench on the desktop and in the browser and by the command line |
| system package | its identity (version, service ABI, table version) at the end of a MODULES reply, asked for with bit 2 of the request's flags. An older package ignores the bit: then INFO holds, since both were installed together. It is not a command of its own because the 6-bit command space is full |
| resident core | one record, `DKRT_IDENTITY` (version, service ABI), read from memory and never folded into code. Cores in the field do not have it and need no flash for it |
| `sdk/decl/runtime.toml` | the flash floor and the hash of the flashed part without the identity record |
| host: one `deviceRuntime()` | the version and ABI that modules and services are judged by: the package's. Replaces the comparisons in host-library, transfer-backend, build-view, live-modules and activate-system-package |

**The floor cannot be forgotten.** The build compares the hash of the flashed part with the recorded one. When it differs the build fails until the change is declared:

| Declared | Meaning | What a user sees |
| --- | --- | --- |
| `needed` | the floor becomes this version | a flash is needed |
| `offered`, with a text | a fix that users benefit from | a flash is offered, with the text |
| `silent`, with a reason | no user notices | nothing |

Nothing declared: the build fails. The first change declared `silent` is the identity record itself. A second check builds the runtime once as another release and compares everything outside the record, so the record cannot be bypassed without a red build.

The first floor is 0.21.7, the release of the day the floor was introduced.

**Order of an update.** Read the old package and keep a copy on the computer; services, then package, each verified; one restart. A break in between leaves the old package with some new services: these are refused, and running the update again completes it. If the new package does not start, the core still answers; the Workbench offers to put the old package and services back.

**Tests.** The rule over a table of core and package versions (unit). On the emulator: an image with the core of the floor and the package of today, all modules selected before are selected and loaded after; the same with a break after the first service. This pair runs in the device gate when the flashed part, the package's boundary or the floor changes.

**Not covered.** A package that needs a new function of the core still needs a flash; the "one flash" step of the plan makes these rare.
