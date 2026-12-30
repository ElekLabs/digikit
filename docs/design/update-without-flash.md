# Update digikit without a flash

Status: agreed with Em 2026-12-30, being built. Read from the code; the emulator run of a 0.21.8 package on a 0.21.7 core was made by hand.

**Problem.** digikit is a small flashed core and a system package on the card. The core and the package already have a versioned boundary: a newer package runs on an older core as long as that core has every function the package needs. But the Workbench compares versions with the ones the CORE reports. So each new version number asks for a flash, also when the flashed part did not change.

**Rule.** An update needs a flash only when the core on the device cannot run the new package:

- the resident table has another major, or a smaller minor than the package needs; or
- the core is older than the package's **flash floor**: the oldest core version that this package is known to work with.

An unknown core needs a flash. A fix inside the flashed part that the package does not need is offered as a flash, not demanded.

**Parts**

| Owner | What |
| --- | --- |
| install plan (`patchkit-module` syspkg/install_plan.rs) | the one rule; used by the Workbench on the desktop and in the browser and by the command line |
| system package | a command PACKAGE that says its own version, service ABI and table version. An older package does not know it: then INFO holds, since both were installed together |
| `sdk/decl/runtime.toml` | the flash floor and the hash of the flashed objects without the version words |
| host: one `deviceRuntime()` | the version and ABI that modules and services are judged by: the package's. Replaces the comparisons in host-library, transfer-backend, build-view, live-modules and activate-system-package |

**The floor cannot be forgotten.** The build compares the hash of the flashed objects with the recorded one. When it differs the build fails until the change is declared: "needs a flash" (the floor becomes this version) or "optional" (the floor stays, with a reason).

**Order of an update.** Read the old package and keep a copy on the computer; services, then package, each verified; one restart. A break in between leaves the old package with some new services: these are refused, and running the update again completes it. If the new package does not start, the core still answers; the Workbench offers to put the old package and services back.

**Tests.** The rule over a table of core and package versions (unit). On the emulator: an image with the core of the floor and the package of today, all modules selected before are selected and loaded after; the same with a break after the first service. This pair runs in the device gate when the flashed part, the package's boundary or the floor changes.

**Not covered.** A package that needs a new function of the core still needs a flash; the "one flash" step of the plan makes these rare.
