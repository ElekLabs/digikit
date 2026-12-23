//! The table of the effect pages: its word names, the bound copy (made from the device facts and `rows_info`) and the firmware words.

use super::*;
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::dsp::MAX_FX;
use dkrt_sdk::*;

/// The byte offsets the assembler of the hooks (`fx.dks`, `hooks.rs`) names (`.equ T_NAME, offset`), for the test that compares them with `w`.
pub const ASM_OFFSETS: &[(&str, usize)] = &[
    ("T_FIRST", w::FIRST),
    ("T_SLOTS", w::PAGES),
    ("T_VIDX", w::INDICES / 4),
    ("T_KIT_ARRAY0", w::KIT_ARRAY0),
    ("T_KIT_STRIDE", w::KIT_STRIDE),
    ("T_PROJECT_PTR", w::PROJECT_PTR),
    ("T_TRACKPAGE", w::TRACK_PAGE),
    ("T_TAIL", w::TAIL),
    ("T_ROWS_N", w::ROWS_N),
];

/// Where the kit objects are in the project, as the port anchors `cf.project.value.kit_base`, `kit_stride` and `project_ptr` give them: the numbers the firmware's kit reload uses and the
/// address of its pointer to the project. A host build has none (all 0), and so does a port that lacks the names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KitAnchors {
    pub base: u32,
    pub stride: u32,
    pub project_ptr: u32,
}

impl KitAnchors {
    /// The offset of the Fx array of kit 0 from the project's data block on a device with these facts.
    pub fn first_array(&self, kit_skew: u32, array_off: u32) -> u32 {
        self.base.wrapping_sub(kit_skew).wrapping_add(array_off)
    }

    /// The anchors of the port the file runs on.
    pub fn of_port() -> KitAnchors {
        #[cfg(target_arch = "m68k")]
        {
            extern "C" {
                static project_kit_base: u8;
                static project_kit_stride: u8;
                static project_project_ptr: u8;
            }
            // SAFETY: only the addresses are used, as the numbers the port file resolves them to (0 when the port lacks the name)
            unsafe {
                KitAnchors {
                    base: core::hint::black_box(
                        DevAddr::of_static(core::ptr::addr_of!(project_kit_base)).get(),
                    ),
                    stride: core::hint::black_box(
                        DevAddr::of_static(core::ptr::addr_of!(project_kit_stride)).get(),
                    ),
                    project_ptr: core::hint::black_box(
                        DevAddr::of_static(core::ptr::addr_of!(project_project_ptr)).get(),
                    ),
                }
            }
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            KitAnchors::default()
        }
    }
}

/// The two firmware words of the hooks' file: the stock list of the FX view and the `moveq N,D1` of its builder (the byte at +1 is the stock count). They are the
/// `dk_fw_` words (`DKRT_FXP_FW`) of the file's assembler, which the port file resolves; a host build has no firmware and no words.
pub(crate) fn firmware() -> [u32; 2] {
    #[cfg(target_arch = "m68k")]
    {
        extern "C" {
            static DKRT_FXP_FW: [u32; 2];
        }
        // SAFETY: the words are data of the service file's assembler, linked with this crate
        unsafe { read_volatile(core::ptr::addr_of!(DKRT_FXP_FW)) }
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        [0, 0]
    }
}

/// The table of the effect pages when it is bound, or null (`bind` was not called or refused).
pub(crate) fn bound() -> *const u32 {
    let tab = addr_of_mut!(DKRT_FXP_TAB) as *const u32;
    // SAFETY: `tab` is this file's static
    if unsafe { read_volatile(tab.add(w::MAGIC)) } == INFO_MAGIC {
        tab
    } else {
        core::ptr::null()
    }
}

/// The table of the effect pages as this service reads it, or null (`PageTable::bind` was not called or refused: no `rows_info` or no block of the effect pages in the image, no facts for
/// this device, a build that holds no state for them). It only reads: `Fx::start` binds the table (`PageTable::bind`) before the file's hooks are installed, and a host test binds the
/// fake image's table itself.
pub(crate) unsafe fn info<C: CoreApi>(_core: &C) -> *const u32 {
    bound()
}

/// Bind the facts of the core's device, with `fw` as the firmware words (null: refused).
unsafe fn bind_with<C: CoreApi>(core: &C, fw: [u32; 2]) -> *const u32 {
    match device_facts(core.device_id()) {
        Some(f) => bind_facts_table(core, f, fw),
        None => core::ptr::null(),
    }
}

unsafe fn bind_facts_table<C: CoreApi>(core: &C, f: &DeviceFacts, fw: [u32; 2]) -> *const u32 {
    let tab = addr_of_mut!(DKRT_FXP_TAB) as *mut u32;
    if bind_table(core, f, tab, fw) {
        tab
    } else {
        core::ptr::null()
    }
}

/// Can `f` be bound in this image (the parameter blocks of `rows_info` hold its rows), and its words put into `tab` with the state words filled in.
pub(crate) unsafe fn bind_table<C: CoreApi>(
    core: &C,
    f: &DeviceFacts,
    tab: *mut u32,
    fw: [u32; 2],
) -> bool {
    // the codes of the parameter rows are the image's: the blocks `core/rows` reserved for the effect knobs and the send knobs
    let rows = dkrt_svc_rows::rows_info(core);
    if rows.is_null() {
        return false;
    }
    let (Some(knobs), Some(send)) = (
        dkrt_svc_rows::block::block(rows, f.knob_block),
        dkrt_svc_rows::block::block(rows, f.send_block),
    ) else {
        return false;
    };
    // the state is sized for the most the build supports: facts that ask for more are refused, and so is an image whose blocks hold fewer rows than the facts use
    let (n_values, slots) = (f.values_n as usize, f.slots as usize);
    if slots > MAX_FX
        || n_values > DEFS_MAX
        || n_values / 8 > IDS_MAX
        || n_values > f.value_indices.len()
        || knobs.rows < (slots * WORDS) as u32
        || send.rows < f.send_cells
    {
        return false;
    }
    let mut i = 0;
    while i < IMAGE_WORDS {
        write_volatile(tab.add(i), 0);
        i += 1;
    }
    let anchors = KitAnchors::of_port();
    let consts = [
        (w::DEVICE, f.device),
        (w::ROW_SIZE, ROW_BYTES as u32),
        (w::FIRST, f.page_first),
        (w::PAGES, f.slots),
        (w::LIST_CAP, LIST_WORDS as u32),
        (w::P_FIRST, knobs.first),
        (w::KNOB_ROWS, WORDS as u32),
        (w::ARRAY_OFF, f.array_off),
        (w::VALUES_N, f.values_n),
        (w::TPL_PERCENT, f.template_percent),
        (w::TPL_BIPOLAR, f.template_bipolar),
        (w::TPL_MIX, f.template_mix),
        (w::KIT_PTR, f.kit_ptr),
        (w::KIT_ARRAY0, anchors.first_array(f.kit_skew, f.array_off)),
        (w::KIT_STRIDE, anchors.stride),
        (w::PROJECT_PTR, anchors.project_ptr),
        (w::SEND_CELLS, f.send_cells),
        (w::P_SEND, send.first),
        (w::SEND_IDX, f.send_index[0]),
        (w::SEND_IDX + 1, f.send_index[1]),
        (w::SEND_TEMPLATE, f.send_template),
        (w::SOUND_OFF, f.sound_off),
        (w::SOUND_STRIDE, f.sound_stride),
        (w::TRACK_PAGE, f.track_page),
        (w::TAIL, f.tail_off),
        (w::STOCK, fw[0]),
        (w::STOCK_N, fw[1]),
    ];
    for (word, v) in consts {
        write_volatile(tab.add(word), v);
    }
    i = 0;
    while i < f.value_indices.len() {
        write_volatile((tab as *mut u8).add(w::INDICES + i), f.value_indices[i]);
        i += 1;
    }
    let state = [
        (w::ROWS, DevAddr::of_static(addr_of_mut!(DKRT_FXP_ROWS))),
        (w::LIST, DevAddr::of_static(addr_of_mut!(DKRT_FXP_LIST_BUF))),
        (w::COUNT, DevAddr::of_static(addr_of_mut!(DKRT_FXP_COUNT))),
        (w::IDS, DevAddr::of_static(addr_of_mut!(DKRT_FXP_IDS))),
        (w::DEFS, DevAddr::of_static(addr_of_mut!(DKRT_FXP_DEFS))),
        (
            w::LAST_LOAD,
            DevAddr::of_static(addr_of_mut!(DKRT_FXP_LAST_LOAD)),
        ),
        (w::NLOAD, DevAddr::of_static(addr_of_mut!(DKRT_FXP_NLOAD))),
        (w::NINIT, DevAddr::of_static(addr_of_mut!(DKRT_FXP_NINIT))),
        (
            w::SEND_ROW,
            DevAddr::of_static(addr_of_mut!(DKRT_FXP_SEND_ROW)),
        ),
        (
            w::SEND_COUNT,
            DevAddr::of_static(addr_of_mut!(DKRT_FXP_SEND_COUNT)),
        ),
        (w::NSOUND, DevAddr::of_static(addr_of_mut!(DKRT_FXP_NSOUND))),
    ];
    for (word, addr) in state {
        write_volatile(tab.add(word), addr.get());
    }
    // the host's map places the empty string as a whole, so the addresses of its parts (the strings of a page row) are addresses in it: no code on the device
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = DevAddr::of_static(core::ptr::addr_of!(DKRT_FXP_EMPTY));
    }
    write_volatile(tab.add(w::ROWS_N), f.values_n / 8);
    // the track FX key's list: the track FX page, then the send page (after the effect rows)
    write_volatile(addr_of_mut!(DKRT_FXP_KEY_LIST) as *mut u32, f.track_page);
    write_volatile(
        (addr_of_mut!(DKRT_FXP_KEY_LIST) as *mut u32).add(1),
        f.page_first + f.slots,
    );
    // the magic last: a table is usable only when every word is in
    write_volatile(tab.add(w::MAGIC), INFO_MAGIC);
    true
}

/// The two platform tables the service writes its parameter rows through, as `open_rows` opened them.
pub struct RowTables {
    pub knobs: dkrt_svc_rows::RowTable,
    pub sends: dkrt_svc_rows::RowTable,
}

impl RowTables {
    /// Both tables closed: every verb refuses (a host test that opens none).
    pub const fn closed() -> RowTables {
        RowTables {
            knobs: dkrt_svc_rows::RowTable::CLOSED,
            sends: dkrt_svc_rows::RowTable::CLOSED,
        }
    }
}

/// The platform tables of the effects' knob rows and of the send rows, opened for the service that is starting (`CoreApi::table` answers only inside `start_in`; the handles are issued
/// to each start). The core's refusal (`E_MISSING`: the image has no such table) when it has no such table.
pub unsafe fn open_rows<C: CoreApi>(core: &C) -> Result<RowTables, i32> {
    Ok(RowTables {
        knobs: dkrt_svc_rows::RowTable::open(core, "fx_param_rows")?,
        sends: dkrt_svc_rows::RowTable::open(core, "send_param_rows")?,
    })
}

/// The owner of `DKRT_FXP_TAB`, the table of the effect pages that the assembler of the hooks reads by symbol: only its verbs `bind`, `bind_facts` and `unbind` write it. It holds no
/// state of its own; `Pages` owns the rows the table describes, and the service makes it at start (`PageTable.bind(..)`).
#[derive(Default)]
pub struct PageTable;

impl PageTable {
    /// What `Fx::start` does before the file's hooks are installed: the table is bound for the core's device with the firmware words `fw`, or the file is refused
    /// (`E_NO_REGISTRY`: the image has no `rows_info` with the blocks of the effect pages, or this device has no effect pages).
    pub unsafe fn bind<C: CoreApi>(&mut self, core: &C, fw: [u32; 2]) -> i32 {
        // a second start (a reload of the file) keeps the live table: it is not made again over it
        if bound().is_null() && bind_with(core, fw).is_null() {
            return E_NO_REGISTRY;
        }
        OK
    }

    /// Bind `f` instead of the facts of the core's device (the seam of host tests: facts of a small device, another kit layout); the table is made again over a bound one.
    pub unsafe fn bind_facts<C: CoreApi>(
        &mut self,
        core: &C,
        f: &DeviceFacts,
        fw: [u32; 2],
    ) -> i32 {
        if bind_facts_table(core, f, fw).is_null() {
            E_NO_REGISTRY
        } else {
            OK
        }
    }

    /// Forget the bound table: host tests that change the fake image bind it again.
    pub unsafe fn unbind(&mut self) {
        write_volatile(addr_of_mut!(DKRT_FXP_TAB) as *mut u32, 0);
    }
}

/// The kit's value array index of word `j` of effect row `k`.
#[inline]
pub(crate) unsafe fn value_index(inf: *const u32, k: usize, j: usize) -> u32 {
    read_volatile((inf as *const u8).add(w::INDICES + k * WORDS + j)) as u32
}

/// Whether this image can show effect pages at all (`core/rows` has the blocks and this device has the facts).
pub unsafe fn available<C: CoreApi>(core: &C) -> bool {
    !info(core).is_null()
}
