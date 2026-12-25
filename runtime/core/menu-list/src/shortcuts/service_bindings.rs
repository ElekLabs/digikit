//! [`ServiceBindings`]: the [`BindingSource`] of the resident page, over the shortcuts service. It lists the actions (`Q_LIST`, paged), reads the list again when its revision (`Q_REVISION`) moved, starts and ends the capture (`dkrt_service_command`) and reads the
//! chord it took (`Q_CAPTURE`) through a [`ResidentLink`]. The page decides everything; this adapter only translates: the byte layouts are `dkrt_abi::provider::shortcuts_wire` and the paging
//! is `dkrt_abi::provider::query_list`, neither is parsed here.
//!
//! Saving is not the service's: a change goes through the link to the runtime's `UserBindings`, with the module and the action as their stable ids and the source as the service reported it.
//!
//! Stock combinations are not the service's: the table is generated from the device files (`dkrt_abi::stock_combo`), and the confirm is the link's.

use super::{
    ActionId, ActionRow, BindingSource, Captured, Chord, LinkError, ModuleKey, Refused,
    ResidentLink, SaveRefusal, Scope, MODULE_NAME_BYTES,
};
use core::ffi::CStr;
use dkrt_abi::binding::{layer, TargetId};
use dkrt_abi::provider::query_list::{ListItems, ListRequest, CURSOR_END, Q_LIST};
use dkrt_abi::provider::shortcuts_wire::{
    phase, CaptureReport, ListedAction, CAPTURE_NEXT_REQUEST_BYTES, CAPTURE_REPLY_BYTES,
    C_CANCEL_CAPTURE, C_CAPTURE_NEXT, C_REFRESH, FLAG_NO_ROOM, LIST_KIND_ACTION, MAX_ACTIONS,
    Q_CAPTURE, Q_REVISION, REVISION_REPLY_BYTES,
};
use dkrt_abi::stock_combo;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
use dkrt_sdk::{E_CONTRACT, E_TOO_BIG};

#[cfg(test)]
mod tests;

/// The bytes of one page of the list (the service fills a reply with as many items as fit).
const PAGE_BYTES: usize = 512;

/// The first line of the confirm of a stock combination, before the name of what stock does with it.
const USED_BY: &[u8] = b"USED BY ";
/// The second line.
const USE_ANYWAY: &CStr = c"USE ANYWAY?";
/// Room for the first line and its NUL (a stock name has 14 characters at most).
const TITLE_BYTES: usize = 24;

/// One listed action, decoded for the page.
#[derive(Clone, Copy)]
struct Row {
    id: ActionId,
    /// The module that declares the action, as the service names it (the record + 1).
    owner: u8,
    module: [u8; MODULE_NAME_BYTES],
    label: [u8; ACTION_LABEL_BYTES],
    keys: KeyPair,
    /// The module that keeps this action's keys.
    keeper: Option<u8>,
    page_only: bool,
    changed: bool,
    dropped: bool,
}

impl Row {
    const EMPTY: Row = Row {
        id: ActionId(0),
        owner: 0,
        module: [0; MODULE_NAME_BYTES],
        label: [0; ACTION_LABEL_BYTES],
        keys: KeyPair::none(),
        keeper: None,
        page_only: false,
        changed: false,
        dropped: false,
    };
}

/// The text of NUL-padded `bytes`: up to the first NUL, empty when it is not text.
fn text(bytes: &[u8]) -> &str {
    let end = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
    core::str::from_utf8(&bytes[..end]).unwrap_or("")
}

/// The binding source of the SHORTCUTS page over the shortcuts service behind `L`.
pub struct ServiceBindings<L: ResidentLink> {
    link: L,
    /// The list and the buffer the next one is read into: a failed read leaves the list as it was, and no list goes through the UI task's stack.
    rows: [[Row; MAX_ACTIONS]; 2],
    front: usize,
    len: usize,
    /// The service's revision of the list in `rows[front]`.
    revision: u32,
}

impl<L: ResidentLink> ServiceBindings<L> {
    /// The source over `link`, with the actions the service lists now. The error is the link's (`E_MISSING`: the service is not loaded) or `E_TOO_BIG` for a list the adapter cannot hold.
    pub fn open(link: L) -> Result<ServiceBindings<L>, LinkError> {
        let mut source = ServiceBindings {
            link,
            rows: [[Row::EMPTY; MAX_ACTIONS]; 2],
            front: 0,
            len: 0,
            revision: 0,
        };
        source.first_load()?;
        Ok(source)
    }

    /// [`open`](Self::open) straight into `slot`, so no value of this size is built on the stack. On an error `slot` holds nothing and `link` is dropped.
    ///
    /// # Safety
    /// `slot` is valid for writes and aligned; on `Ok` it holds a source the caller drops in place.
    pub unsafe fn init(slot: *mut ServiceBindings<L>, link: L) -> Result<(), LinkError> {
        core::ptr::addr_of_mut!((*slot).link).write(link);
        core::ptr::addr_of_mut!((*slot).front).write(0);
        core::ptr::addr_of_mut!((*slot).len).write(0);
        core::ptr::addr_of_mut!((*slot).revision).write(0);
        let rows = core::ptr::addr_of_mut!((*slot).rows).cast::<Row>();
        for i in 0..2 * MAX_ACTIONS {
            rows.add(i).write(Row::EMPTY);
        }
        let loaded = (*slot).first_load();
        if loaded.is_err() {
            core::ptr::drop_in_place(core::ptr::addr_of_mut!((*slot).link));
        }
        loaded
    }

    fn first_load(&mut self) -> Result<(), LinkError> {
        let revision = Self::read_revision(&mut self.link)?;
        self.load(revision)
    }

    /// Reads the list that has `revision`. A failure leaves the list as it was.
    fn load(&mut self, revision: u32) -> Result<(), LinkError> {
        let back = 1 - self.front;
        self.len = Self::read_list(&mut self.link, &mut self.rows[back])?;
        self.front = back;
        self.revision = revision;
        Ok(())
    }

    fn rows(&self) -> &[Row] {
        &self.rows[self.front][..self.len]
    }

    fn read_revision(link: &mut L) -> Result<u32, LinkError> {
        let mut reply = [0u8; REVISION_REPLY_BYTES];
        let n = link.query(Q_REVISION, &[], &mut reply)?;
        if n != REVISION_REPLY_BYTES {
            return Err(E_CONTRACT);
        }
        Ok(u32::from_be_bytes(reply))
    }

    /// Reads the whole list from the service into `rows`; the number of rows.
    fn read_list(link: &mut L, rows: &mut [Row; MAX_ACTIONS]) -> Result<usize, LinkError> {
        let mut len = 0;
        let mut cursor = 0;
        let mut reply = [0u8; PAGE_BYTES];
        loop {
            let request = ListRequest {
                kind: LIST_KIND_ACTION,
                cursor,
            }
            .to_bytes();
            let n = link.query(Q_LIST, &request, &mut reply)?;
            let items = ListItems::parse(reply.get(..n).ok_or(E_TOO_BIG)?)?;
            let next = items.next_cursor();
            for item in items {
                let Some(action) = ListedAction::read(&item) else {
                    continue;
                };
                *rows.get_mut(len).ok_or(E_TOO_BIG)? = Self::row_of(link, &action);
                len += 1;
            }
            if next == CURSOR_END {
                break;
            }
            cursor = next;
        }
        Ok(len)
    }

    fn row_of(link: &L, action: &ListedAction<'_>) -> Row {
        let mut row = Row::EMPTY;
        row.id = ActionId(u64::from(action.consumer) << 32 | u64::from(action.id));
        row.owner = action.consumer;
        // the service names a module by its record + 1
        if !link.module_name(action.consumer.wrapping_sub(1), &mut row.module) {
            row.module = [0; MODULE_NAME_BYTES];
        }
        let label = &action.label[..action.label.len().min(ACTION_LABEL_BYTES)];
        row.label[..label.len()].copy_from_slice(label);
        if action.bound() {
            row.keys = KeyPair::new(
                action.hold as u8,
                KeyRange::new(action.press_first as u8, action.press_count),
            );
        }
        row.keeper = action.keeper.filter(|_| action.clashed()).map(|(o, _)| o);
        row.page_only = action.scope != 0;
        row.changed = action.layer != layer::MODULE_DEFAULT;
        row.dropped = action.flags & FLAG_NO_ROOM != 0;
        row
    }

    /// The runtime's name of action `id`: the hashes of its module's id and of its own.
    fn target(&self, id: ActionId) -> Option<TargetId> {
        let row = self.rows().iter().find(|r| r.id == id)?;
        let module = text(&row.module);
        (!module.is_empty())
            .then(|| TargetId::new(dkheader::name_hash_bytes(module.as_bytes()), id.0 as u32))
    }

    /// A change was saved: the service reads it now, so that the page shows it at once. A service that does not answer reads it at its next pass.
    fn saved(&mut self) {
        let _ = self.link.command(C_REFRESH, &[]);
        self.sync();
    }

    /// The link, for a host that plays the other side of it.
    pub fn link_mut(&mut self) -> &mut L {
        &mut self.link
    }
}

impl<L: ResidentLink> BindingSource for ServiceBindings<L> {
    fn sync(&mut self) -> bool {
        match Self::read_revision(&mut self.link) {
            Ok(revision) if revision != self.revision => self.load(revision).is_ok(),
            _ => false,
        }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn action(&self, index: usize) -> ActionRow<'_> {
        let row = &self.rows()[index];
        ActionRow {
            id: row.id,
            module_key: ModuleKey(row.owner),
            module: text(&row.module),
            label: text(&row.label),
            keys: row.keys,
            clashed_by: row.keeper.and_then(|owner| {
                self.rows()
                    .iter()
                    .find(|r| r.owner == owner)
                    .map(|r| text(&r.module))
            }),
            page_only: row.page_only,
            changed: row.changed,
            dropped: row.dropped,
        }
    }

    fn capture_next(&mut self, id: ActionId) -> Result<(), Refused> {
        let row = self.rows().iter().find(|r| r.id == id).ok_or(Refused)?;
        let mut request = [0u8; CAPTURE_NEXT_REQUEST_BYTES];
        request[0] = row.owner;
        request[4..].copy_from_slice(&(id.0 as u32).to_be_bytes());
        self.link
            .command(C_CAPTURE_NEXT, &request)
            .map_err(|_| Refused)
    }

    /// A failed call leaves the service as it is: it can only be gone, and then nothing captures.
    fn cancel_capture(&mut self) {
        let _ = self.link.command(C_CANCEL_CAPTURE, &[]);
    }

    /// A service that cannot be asked, or whose report cannot be read, has no capture left: the page is told it ended.
    fn take_captured(&mut self) -> Captured {
        let mut reply = [0u8; CAPTURE_REPLY_BYTES];
        let report = self
            .link
            .query(Q_CAPTURE, &[], &mut reply)
            .ok()
            .and_then(|n| CaptureReport::read(reply.get(..n)?));
        match report {
            Some(r) if r.phase == phase::WAITING => Captured::Pending,
            Some(r) if r.phase == phase::CAPTURED => {
                self.cancel_capture();
                Captured::Chord(Chord {
                    keys: KeyPair::new(
                        r.hold as u8,
                        KeyRange::new(r.press_first as u8, r.press_count),
                    ),
                    source: r.source,
                })
            }
            _ => {
                self.cancel_capture();
                Captured::Ended
            }
        }
    }

    fn can_change(&self) -> bool {
        self.link.can_save()
    }

    fn has_project(&self) -> bool {
        self.link.has_project()
    }

    fn rebind(&mut self, id: ActionId, chord: Chord, scope: Scope) -> Result<(), SaveRefusal> {
        let target = self.target(id).ok_or(SaveRefusal::ModuleGone)?;
        self.link.rebind(target, scope, chord.source)?;
        self.saved();
        Ok(())
    }

    fn reset(&mut self, id: ActionId) -> Result<(), SaveRefusal> {
        let target = self.target(id).ok_or(SaveRefusal::ModuleGone)?;
        self.link.reset(target)?;
        self.saved();
        Ok(())
    }

    fn stock_action(&self, keys: &KeyPair) -> Option<&str> {
        stock_combo::stock_action(self.link.device_id(), keys)
    }

    /// `USED BY <name>` / `USE ANYWAY?`; refused for keys that are free.
    fn confirm_stock(&mut self, keys: &KeyPair) -> Result<(), Refused> {
        let name = stock_combo::stock_action(self.link.device_id(), keys).ok_or(Refused)?;
        let mut title = [0u8; TITLE_BYTES];
        // the last byte stays NUL
        for (slot, b) in title[..TITLE_BYTES - 1]
            .iter_mut()
            .zip(USED_BY.iter().chain(name.as_bytes()))
        {
            *slot = *b;
        }
        let title = CStr::from_bytes_until_nul(&title).map_err(|_| Refused)?;
        self.link.confirm(title, USE_ANYWAY)
    }
}
