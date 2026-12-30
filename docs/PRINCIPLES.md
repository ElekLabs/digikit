# Principles

Digikit aims to be a sustainable, extensible firmware platform, rather than simply a collection of firmware modifications.

The success of the project is not measured by the number of modules, supported devices or features it ships, but by how reliably, safely and predictably its capabilities can be extended over time.

These principles guide what we build and why. [Engineering](ENGINEERING.md) describes how we apply them in code, and [Architecture](ARCHITECTURE.md) describes the system itself.

## 1. The user's device comes first

People run digikit on instruments they own, play and rely on, with work on them that cannot be replaced.

A device should always have a way back to its stock firmware. Projects, samples and settings belong to the user, and no feature is worth putting them at risk. When something goes wrong, digikit should stop safely, say what happened and leave the device usable.

## 2. Foundations before features

Invest in architecture, infrastructure and correctness before accelerating feature development. Prefer vertical maturity over horizontal expansion, and avoid introducing capabilities faster than the platform can reliably accommodate them.

A new capability should strengthen the platform rather than introduce another exception to its design.

## 3. Complexity must earn its place

Every abstraction, dependency and subsystem introduces a maintenance cost.

Prefer cohesive, composable systems with explicit responsibilities. Avoid speculative abstractions, unnecessary indirection and device-specific logic leaking across architectural boundaries.

## 4. Extensibility is a measurable property

Adding the hundredth module should be easier, safer and more predictable than adding the tenth.

Modules should exercise existing architectural capabilities rather than continually introduce new infrastructure, bespoke hooks or special cases.

## 5. Correctness before novelty

Successful compilation, firmware patching and device booting are necessary but insufficient measures of correctness.

Prioritise:

- Runtime stability and memory safety.
- DSP correctness and audio quality.
- Resource management and lifecycle guarantees.
- Module interoperability.
- Performance within hardware constraints.
- Predictable failure and recovery behaviour.

## 6. Verification over assumptions

Engineering claims should be supported by reproducible evidence wherever practical.

Invest in emulation, automated testing, profiling, regression detection and hardware validation. Clearly distinguish verified behaviour from assumptions and experimental findings.

## 7. Architecture should be enforced, not merely documented

Architectural boundaries, compatibility contracts and resource constraints should be mechanically enforced wherever possible.

The integrity of the system should not depend solely on individual contributors remembering its conventions.

## 8. AI accelerates engineering, not accountability

AI-assisted development can significantly increase implementation velocity, but it does not replace engineering judgement, system design or verification.

Generated code is subject to the same standards as manually authored code. The ability to implement a feature quickly is not sufficient justification for introducing it.

## 9. Respect provenance and prior work

Maintain transparent attribution, dependency provenance and licensing compliance.

Distinguish original contributions from upstream work, adaptations and independently developed implementations.

## 10. Build for the long term

Prefer decisions that preserve the ability to understand, maintain, verify and extend the system years into the future.

Consolidation, simplification, refactoring and removal are legitimate forms of progress. Technical debt should be treated as a constraint on future development, not an inevitable consequence of it.

Digikit should become more capable without becoming proportionally more fragile.

---

**The objective is not to build the most modifications. It is to build a platform on which great modifications can be built.**
