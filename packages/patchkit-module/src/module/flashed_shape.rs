//! `Manifest::flashed_shape`: the manifest as `BuiltFrom` hashes it.

use super::Manifest;

impl Manifest {
    /// The parts of a manifest that shape the flashed bytes, as one text. Left out: what the module is, the generators (their output is in the
    /// objects), the system package's object (on the card), the firmware list and the rules that only the port resolver reads. A new field has to
    /// be sorted into one of the two here.
    pub(crate) fn flashed_shape(&self) -> String {
        let Manifest {
            module: _,
            targets: _,
            system_package: _,
            anchor_rule: _,
            gens: _,
            lowered: _,
            shortcut_old: _,
            param_old: _,
            page_old: _,
            voice_old: _,
            sample_tracks,
            interrupts,
            object,
            op,
            slot,
            info,
            table,
            claim,
            repack,
            section,
            registry,
            entry,
            machine,
            param,
            page,
            native_page,
            voice,
            machines,
            fxs,
            records,
            exports,
            service_imports,
            hooks,
            firmware,
            patches,
            fills,
            service,
            uses,
        } = self;
        format!(
            "{:?}{:?}",
            (
                sample_tracks,
                interrupts,
                object,
                op,
                slot,
                info,
                table,
                claim,
                repack,
                section,
                registry,
                entry
            ),
            (
                (machine, param, page, native_page, voice, machines, fxs),
                (records, exports, service_imports, hooks, firmware, patches),
                (fills, service, uses)
            )
        )
    }
}
