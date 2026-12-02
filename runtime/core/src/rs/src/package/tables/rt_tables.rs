use super::column_mem::ColumnMem;
use super::irq_mask::{IrqMask, PlatformMask};
use super::{MaskedRows, ModuleMemory, ResidentModules, UiPasses};
use crate::package::core_api::RealCore;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::mem::FwMem;
use dkrt_tables::{PlatformTables, Row, ServiceTables, TableDesc, TableError};

/// The tables of this run: [`ServiceTables`] over the real [`MaskedRows`] and the UI-pass clock. `RealCore`'s `table*` verbs and the lifecycle's `vacate`, `sweep` and `quiet`
/// work on it. It lives in a static of the UI task, zero until [`start`] (the boot): no table is bound then, so every verb answers `E_MISSING` or `E_CONTEXT`.
pub(crate) type RtTables =
    ServiceTables<'static, MaskedRows<'static, RealCore, ResidentModules, PlatformMask>, UiPasses>;

/// One table of the image as the runtime binds it: its descriptor, its row-state block (the image's reserve), where its columns lie and the platform's own functions.
pub(crate) struct ImageTable {
    pub(crate) desc: TableDesc,
    pub(crate) rows: &'static mut [Row],
    pub(crate) columns: [ColumnMem; dkrt_tables::COLUMNS_MAX],
    pub(crate) fill: u32,
    pub(crate) vacate: u32,
}

static mut TABLES: MaybeUninit<RtTables> = MaybeUninit::uninit();
static mut UP: bool = false;

/// The tables, once [`start`] has run.
pub(crate) fn get() -> Option<&'static mut RtTables> {
    unsafe {
        if *addr_of_mut!(UP) {
            Some(&mut *(*addr_of_mut!(TABLES)).as_mut_ptr())
        } else {
            None
        }
    }
}

/// Binds `tables` and starts the tables of this run: the writer learns where each lies, the tables get their row states. The boot calls it once, after the image's descriptors are
/// read. `BadDesc`, `DuplicateName` or `Full` leave the tables unstarted.
///
/// # Safety
/// The UI task, once; the memory the columns name is the image's.
pub(crate) unsafe fn start(
    tables: impl IntoIterator<Item = ImageTable>,
) -> Result<&'static mut RtTables, TableError> {
    let up = assemble(
        tables,
        &crate::package::core_api::REAL_CORE,
        ResidentModules,
        PlatformMask,
    )?;
    (*addr_of_mut!(TABLES)).write(up);
    *addr_of_mut!(UP) = true;
    Ok(&mut *(*addr_of_mut!(TABLES)).as_mut_ptr())
}

/// The tables of `tables` over the memory `mem`: the writer told where each lies, each descriptor bound over its row-state block. [`start`] gives it the firmware's memory; a host test of
/// the image's bytes gives a memory of its own.
pub(crate) fn assemble<'m, M: FwMem, R: ModuleMemory, X: IrqMask>(
    tables: impl IntoIterator<Item = ImageTable>,
    mem: &'m M,
    modules: R,
    mask: X,
) -> Result<ServiceTables<'static, MaskedRows<'m, M, R, X>, UiPasses>, TableError> {
    let mut writer = MaskedRows::new(mem, modules, mask);
    let mut bound = [const { None }; dkrt_tables::TABLES_MAX];
    let mut n = 0;
    for t in tables {
        let ncol = t.desc.columns() as usize;
        writer.add_table(&t.desc, &t.columns[..ncol], t.fill, t.vacate)?;
        *bound.get_mut(n).ok_or(TableError::Full)? = Some((t.desc, t.rows));
        n += 1;
    }
    let tables = PlatformTables::bind_all(bound.into_iter().flatten())?;
    Ok(ServiceTables::new(tables, writer, UiPasses::new()))
}

/// The tables of the image are not up: forget them (host tests start each case afresh).
#[cfg(test)]
pub(crate) fn stop() {
    unsafe { *addr_of_mut!(UP) = false }
}

#[cfg(test)]
pub(crate) mod tests;
