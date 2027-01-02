//! [`PackedDeclaration`]: the declaration of a packed module with its manifest: the machines, effects, parameters and custom pages a content module declares as const tables
//! (sdk/include/dk/platform/declaration.h), read from the built image at pack time and judged by `module_tables::check` (docs/design/parameter-table.md). What needs the module's
//! manifest and files is in `against_manifest`.

mod against_manifest;
mod refusal;

pub use against_manifest::ID_LIST;

use crate::declaration_feature::{DeclarationFeature, DeclarationFeatures};
use crate::error::*;
use crate::image_reader::ImageReader;
use crate::module_shortcuts::TableSizes;
use crate::packed_table::{EntrySizes, PackedTable};
use dkrt_sdk::choice::{GLYPH_OFF_KIND, narrow_number};
use dkrt_sdk::declaration as layout;
use module_tables::{Declaration, Memory, ParameterDef, RecordSizes, TableKind, check};

/// One machine or effect, with the routes of an effect.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unit {
    id: String,
    routes: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackedDeclaration {
    machines: Vec<Unit>,
    effects: Vec<Unit>,
    /// (the unit's id, `-` for a setting of the module; the parameter's id; `DK_PARAM_KEEPS_LEVEL`), in table order
    parameters: Vec<(String, String, bool)>,
    pages: u32,
    /// The newer fields and flags that the parameters use.
    features: DeclarationFeatures,
    exports: Vec<(u32, u32)>,
    /// (the parameter's id, how many values): the narrow numbers of the machines, which the firmware smooths
    gliding: Vec<(String, i32)>,
}

fn tables() -> [(TableKind, PackedTable); 4] {
    let max = crate::sdkgen::limits_max();
    let table = |kind, table, count, max| {
        let entry = EntrySizes::GivenOut(RecordSizes::of(kind));
        (
            kind,
            PackedTable {
                table,
                count,
                entry,
                max,
            },
        )
    };
    [
        table(
            TableKind::Machines,
            "dk_module_machines",
            "dk_module_machines_count",
            max.machine_rows as u32,
        ),
        table(
            TableKind::Effects,
            "dk_module_effects",
            "dk_module_effects_count",
            max.fx_slots as u32,
        ),
        table(
            TableKind::Parameters,
            "dk_module_parameters",
            "dk_module_parameters_count",
            max.param_rows as u32,
        ),
        table(
            TableKind::Pages,
            "dk_module_pages",
            "dk_module_pages_count",
            max.machine_pages as u32,
        ),
    ]
}

/// The newer fields and flags that one parameter uses.
fn features_of<M: Memory>(p: &ParameterDef<M>) -> impl Iterator<Item = DeclarationFeature> {
    use DeclarationFeature::*;
    let [offered, retired] = p.options();
    let keeps_level = u32::from(p.flags()) & layout::PARAMETER_FLAG_KEEPS_LEVEL != 0;
    let stepped = u32::from(p.flags()) & layout::PARAMETER_FLAG_STEPPED != 0;
    [
        (SettingWord, p.unit().is_none() && p.has_word()),
        (Offered, offered != 0),
        (Retired, retired != 0),
        (Depends, p.depends().is_some()),
        (KeepsLevel, keeps_level),
        (Stepped, stepped),
    ]
    .into_iter()
    .filter_map(|(feature, used)| used.then_some(feature))
}

impl PackedDeclaration {
    /// Reads and judges the tables of the module, as `ModuleShortcuts::extract` reads the action tables: `relocs` are the relocations (image offset, kind) and `symbol` gives the
    /// image offset of a global symbol. A module with no table has an empty result.
    pub fn extract(
        image: &[u8],
        relocs: &[(u32, u32)],
        symbol: &dyn Fn(&str) -> Result<Option<u32>>,
        sizes: TableSizes,
    ) -> Result<PackedDeclaration> {
        let r = ImageReader::new(image, relocs);
        let described = tables();
        let mut found = [module_tables::Table::NONE; 4];
        let mut exports = vec![];
        for ((_, table), found) in described.iter().zip(found.iter_mut()) {
            *found = table.find(&r, symbol, &sizes)?;
            if found.count() != 0 {
                exports.extend(table.exports(symbol)?);
            }
        }
        let [machines, effects, parameters, pages] = found;
        let declaration = Declaration::new(r.memory(), machines, effects, parameters, pages);
        check(&declaration).map_err(|p| refusal::of(&declaration, &p))?;
        // the check read every entry, so each reads again
        let read = |p: module_tables::Problem| refusal::of(&declaration, &p);
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut out = PackedDeclaration {
            pages: declaration.count(TableKind::Pages),
            exports,
            ..Default::default()
        };
        for i in 0..declaration.count(TableKind::Machines) {
            let machine = declaration.machine(i).map_err(read)?;
            out.machines.push(Unit {
                id: text(machine.identity().id()),
                routes: 0,
            });
        }
        for i in 0..declaration.count(TableKind::Effects) {
            let effect = declaration.effect(i).map_err(read)?;
            out.effects.push(Unit {
                id: text(effect.identity().id()),
                routes: effect.routes(),
            });
        }
        for i in 0..declaration.count(TableKind::Parameters) {
            let parameter = declaration.parameter(i).map_err(read)?;
            features_of(&parameter).for_each(|f| out.features.add(f));
            let unit = parameter.unit().map_or_else(|| "-".to_string(), text);
            let glyph = parameter
                .glyph()
                .and_then(|at| image.get(at as usize + GLYPH_OFF_KIND));
            let narrow = narrow_number(
                parameter.min(),
                parameter.max(),
                u32::from(parameter.feel()),
                parameter.options()[0],
                glyph.copied().unwrap_or(0),
            );
            if let Some(steps) = narrow.filter(|_| out.machines.iter().any(|m| m.id == unit)) {
                out.gliding.push((text(parameter.id()), steps));
            }
            let keeps_level =
                u32::from(parameter.flags()) & layout::PARAMETER_FLAG_KEEPS_LEVEL != 0;
            out.parameters
                .push((unit, text(parameter.id()), keeps_level));
        }
        Ok(out)
    }

    /// The declaration of a packed file, found by its `EXPORTS` items (its counts were checked against the object when it was packed).
    pub fn of_packed(dkm: &crate::dkm::Dkm) -> Result<PackedDeclaration> {
        let header = dkheader::PackageHeader::parse(&dkm.register).ok();
        let exports = header
            .and_then(|t| t.items(dkheader::tag::EXPORTS))
            .map_or(&[][..], |(_, items)| items);
        let symbol = |name: &str| {
            let hash = dkheader::name_hash(name);
            Ok(exports.as_chunks::<8>().0.iter().find_map(|item| {
                let word = |at: usize| {
                    u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
                };
                (word(0) == hash).then(|| word(4))
            }))
        };
        Self::extract(&dkm.image, &dkm.reloc_words(), &symbol, TableSizes::Packed)
    }

    /// A warning for each parameter of a machine that looks like a list of modes and is declared as a number: the firmware smooths it, so a change plays the values
    /// between two modes for a time.
    pub fn warnings(&self, module: &str) -> Vec<String> {
        self.gliding
            .iter()
            .map(|(id, steps)| {
                format!(
                    "{module}: parameter {id:?} has {steps} values and is a number, so the sound glides from one to the next. If they are modes, declare a list: \
                     offered (DK_OFFERED, values 0 to 7), the row DK_ROW_ONOFF for two, or a glyph with one picture for each state"
                )
            })
            .collect()
    }

    /// The `EXPORTS` items of the tables that have entries.
    pub fn exports(&self) -> &[(u32, u32)] {
        &self.exports
    }

    pub fn declares_machines(&self) -> bool {
        !self.machines.is_empty()
    }

    pub fn features(&self) -> DeclarationFeatures {
        self.features
    }

    pub fn declares_effects(&self) -> bool {
        !self.effects.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.machines.is_empty()
            && self.effects.is_empty()
            && self.parameters.is_empty()
            && self.pages == 0
    }
}

#[cfg(test)]
mod tests;
