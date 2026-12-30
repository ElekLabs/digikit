//! Status codes, request bodies and reply parsers.

use crate::codec::*;
use crate::gen_proto::{
    CAP_CORE_IDENTITY, CAP_FW_ID, CAP_LOG, CAP_LOGCFG, CAP_PEEK, CAP_RESTART, CAP_SELECT,
    CAP_SVC_ABI,
};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Msg,
    Path,
    Full,
    State,
    Offset,
    Length,
    Hash,
    Write,
    Read,
    NoFile,
    Proto,
    NoStore,
    Unknown(i8),
}

impl Status {
    pub fn from_code(c: i8) -> Status {
        match c {
            0 => Status::Ok,
            -50 => Status::Msg,
            -51 => Status::Path,
            -52 => Status::Full,
            -53 => Status::State,
            -54 => Status::Offset,
            -55 => Status::Length,
            -56 => Status::Hash,
            -57 => Status::Write,
            -58 => Status::Read,
            -59 => Status::NoFile,
            -60 => Status::Proto,
            -61 => Status::NoStore,
            other => Status::Unknown(other),
        }
    }
    pub fn code(self) -> i8 {
        match self {
            Status::Ok => 0,
            Status::Msg => -50,
            Status::Path => -51,
            Status::Full => -52,
            Status::State => -53,
            Status::Offset => -54,
            Status::Length => -55,
            Status::Hash => -56,
            Status::Write => -57,
            Status::Read => -58,
            Status::NoFile => -59,
            Status::Proto => -60,
            Status::NoStore => -61,
            Status::Unknown(c) => c,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Status::Ok => "OK",
            Status::Msg => "E_MSG",
            Status::Path => "E_PATH",
            Status::Full => "E_FULL",
            Status::State => "E_STATE",
            Status::Offset => "E_OFFSET",
            Status::Length => "E_LENGTH",
            Status::Hash => "E_HASH",
            Status::Write => "E_WRITE",
            Status::Read => "E_READ",
            Status::NoFile => "E_NOFILE",
            Status::Proto => "E_PROTO",
            Status::NoStore => "E_NOSTORE",
            Status::Unknown(_) => "E_UNKNOWN",
        }
    }
    pub fn meaning(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Msg => "body too short or malformed",
            Status::Path => "path breaks the store rules",
            Status::Full => "not enough free sectors in the store (repack, or remove files)",
            Status::State => "no upload open",
            Status::Offset => "offset is neither the next byte nor a retry of the previous chunk",
            Status::Length => "chunk length breaks the rule, or the file would pass its size",
            Status::Hash => "the staged file does not match the file hash sent with BEGIN",
            Status::Write => "the firmware's block write failed",
            Status::Read => "the firmware's block read failed",
            Status::NoFile => "that path is not in the store",
            Status::Proto => "unknown protocol version or command",
            Status::NoStore => {
                "the device has no usable store: the card is too small for it (every store command, CLEAR too, is refused), or the store header is unreadable or the area holds other data (CLEAR still works then)"
            }
            Status::Unknown(_) => "unknown status code",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The device answered with a non-zero status. `free_bytes` is set for `E_FULL`.
    Device {
        status: Status,
        free_bytes: Option<u32>,
    },
    /// The transport failed (port closed, write error).
    Transport(String),
    /// No reply after the retries.
    Timeout,
    /// The reply did not parse, or came for another command.
    Protocol(String),
    /// The host refused before sending (bad path, file too large, missing files for a repack).
    Request(String),
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Device { status, free_bytes } => {
                write!(f, "{} ({})", status.name(), status.meaning())?;
                if let Some(b) = free_bytes {
                    write!(f, ", {b} bytes free")?;
                }
                Ok(())
            }
            Error::Transport(m) => write!(f, "transport: {m}"),
            Error::Timeout => write!(f, "no reply from the device"),
            Error::Protocol(m) => write!(f, "protocol: {m}"),
            Error::Request(m) => write!(f, "{m}"),
            Error::Cancelled => write!(f, "cancelled"),
        }
    }
}
impl std::error::Error for Error {}

/// A reply split into its status and the body after it. A non-zero status is an `Err`.
pub fn reply_body(m: &Message) -> Result<&[u8], Error> {
    let Some((&s, rest)) = m.body.split_first() else {
        return Err(Error::Protocol("reply without a status".into()));
    };
    let status = Status::from_code(s as i8);
    if status == Status::Ok {
        return Ok(rest);
    }
    let free_bytes = (status == Status::Full && rest.len() >= 4)
        .then(|| u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]));
    Err(Error::Device { status, free_bytes })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub protocol: u16,
    pub runtime_version: u16,
    pub port: String,
    pub free_bytes: u32,
    pub max_chunk: u32,
    pub flags: u8,
    /// Sequence numbers of the oldest and newest log event (runtime 0.0.3 and later).
    pub log_oldest: Option<u32>,
    pub log_newest: Option<u32>,
    /// The whole packed runtime version (major << 16 | minor << 8 | patch), when the reply carries it.
    pub runtime32: Option<u32>,
    /// The capability bits (`CAP_*`), when the reply carries them.
    pub caps: Option<u32>,
    /// The id of the flashed image, when the reply carries it (runtime 0.5.2 and later; all zero when patchkit stamped none).
    pub image_id: Option<[u8; 8]>,
    /// The runtime's ABI fingerprint for service files (`CAP_SVC_ABI`; the word a `.dks` carries at header 0x3c), when the reply carries it.
    pub svc_abi: Option<u32>,
    /// The firmware identity of the image (`CAP_FW_ID`): the first 8 bytes of the SHA-256 of the stock firmware, which names the port file; after `svc_abi`.
    pub fw_id: Option<[u8; 8]>,
    /// The resident core's boot report, when the reply carries it (after the card words, as `parseBootReport` in dk-session reads it).
    pub boot: Option<BootReport>,
    /// The core revision and resident table version (`CAP_CORE_IDENTITY`, the last 8 bytes); 0 and none for a core without them.
    pub core_revision: u32,
    pub core_table: Option<(u16, u16)>,
}

/// The boot record of the running boot as INFO reports it: what tells one boot from the next when no log is readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootReport {
    pub sequence: u32,
    pub counter: u32,
    pub reason: u32,
    pub core_cause: u32,
    pub stable: bool,
}

impl BootReport {
    /// Is `self` the report of a later boot than `before`? The same rule as `bootChanged` in dk-session: the counter is the value the record held when the boot began and a boot that did
    /// not stay up for the stable period leaves it raised; a stable boot cleared it and a new boot is not stable yet; a restart that changes how the card boots shows in
    /// reason, core cause and selection sequence.
    pub fn is_later_than(&self, before: &BootReport) -> bool {
        self.counter != before.counter
            || (before.stable && !self.stable)
            || self.reason != before.reason
            || self.core_cause != before.core_cause
            || self.sequence != before.sequence
    }
}

const BOOT_MAGIC: u32 = 0x444b_4231;
const BOOT_HEADER_BYTES: usize = 32;

fn parse_boot_report(body: &[u8]) -> Option<BootReport> {
    let mut c = Cur(body);
    if body.len() < BOOT_HEADER_BYTES || c.u32().ok()? != BOOT_MAGIC {
        return None;
    }
    let sequence = c.u32().ok()?;
    let counter = c.u32().ok()?;
    let reason = c.u32().ok()?;
    let core_cause = c.u32().ok()?;
    let stable = c.u32().ok()?;
    let selected = c.u32().ok()? as usize;
    if stable > 1 || body.len() < BOOT_HEADER_BYTES + 4 * selected {
        return None;
    }
    Some(BootReport {
        sequence,
        counter,
        reason,
        core_cause,
        stable: stable == 1,
    })
}

impl Info {
    /// The packed runtime version: the 32-bit field when present, else the 16-bit one.
    pub fn runtime(&self) -> u32 {
        self.runtime32.unwrap_or(u32::from(self.runtime_version))
    }
    /// The capability bits: the reply's `caps`, or for a runtime that sends none the features it is known to have by version
    /// (LOG and PEEK since 0.0.3, SELECT and RESTART since 0.0.4, LOGCFG since 0.1.0; MODULES only by `caps`).
    pub fn caps(&self) -> u32 {
        if let Some(c) = self.caps {
            return c;
        }
        let v = self.runtime();
        let mut c = 0;
        if v >= 0x03 {
            c |= CAP_LOG | CAP_PEEK;
        }
        if v >= 0x04 {
            c |= CAP_SELECT | CAP_RESTART;
        }
        if v >= 0x0100 {
            c |= CAP_LOGCFG;
        }
        c
    }
    pub fn has_cap(&self, cap: u32) -> bool {
        self.caps() & cap == cap
    }
    pub fn safe_mode(&self) -> bool {
        self.flags & 1 != 0
    }
    pub fn upload_open(&self) -> bool {
        self.flags & 2 != 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: u32,
    pub hash: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPage {
    pub total: u32,
    pub entries: Vec<Entry>,
}

struct Cur<'a>(&'a [u8]);
impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        if self.0.len() < n {
            return Err(Error::Protocol("reply too short".into()));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Error> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, Error> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn cstr(&mut self) -> Result<String, Error> {
        let n = self
            .0
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| Error::Protocol("string without NUL".into()))?;
        let s = String::from_utf8_lossy(self.take(n)?).into_owned();
        self.take(1)?;
        Ok(s)
    }
}

/// What a host says to a runtime without `CAP_FILEHASH`: its store keeps SHA-256, this host sends the content hash.
pub const OLD_STORE: &str = "Update the firmware: this runtime uses the old store format";

pub fn parse_info(body: &[u8]) -> Result<Info, Error> {
    let mut c = Cur(body);
    let protocol = c.u16()?;
    let runtime_version = c.u16()?;
    let port = c.cstr()?;
    // the runtime writes the id in a 4-byte field: a name of fewer than 3 characters is followed by more NULs
    c.take(3usize.saturating_sub(port.len()).min(c.0.len()))?;
    let free_bytes = c.u32()?;
    let max_chunk = c.u32()?;
    let flags = c.u8()?;
    // what follows was appended by later runtimes: present only when the reply is long enough
    let (log_oldest, log_newest) = if c.0.len() >= 8 {
        (Some(c.u32()?), Some(c.u32()?))
    } else {
        (None, None)
    };
    let (runtime32, caps) = if log_oldest.is_some() && c.0.len() >= 8 {
        (Some(c.u32()?), Some(c.u32()?))
    } else {
        (None, None)
    };
    let image_id = if caps.is_some() && c.0.len() >= 8 {
        Some(c.take(8)?.try_into().expect("8 bytes"))
    } else {
        None
    };
    let svc_abi =
        if image_id.is_some() && caps.is_some_and(|c| c & CAP_SVC_ABI != 0) && c.0.len() >= 4 {
            Some(c.u32()?)
        } else {
            None
        };
    let fw_id = if svc_abi.is_some() && caps.is_some_and(|c| c & CAP_FW_ID != 0) && c.0.len() >= 8 {
        Some(c.take(8)?.try_into().expect("8 bytes"))
    } else {
        None
    };
    // then the card's capacity and check state (8 bytes) and the card write guard (24 bytes), then the boot report
    let boot = if svc_abi.is_some() && c.0.len() >= 32 {
        c.take(32)?;
        parse_boot_report(c.0)
    } else {
        None
    };
    let identity = match (caps, body.last_chunk::<8>()) {
        (Some(c), Some(l)) if c & CAP_CORE_IDENTITY != 0 => Some([
            u32::from_be_bytes([l[0], l[1], l[2], l[3]]),
            u32::from_be_bytes([l[4], l[5], l[6], l[7]]),
        ]),
        _ => None,
    };
    Ok(Info {
        core_revision: identity.map_or(0, |i| i[0]),
        core_table: identity.map(|i| ((i[1] >> 16) as u16, i[1] as u16)),
        protocol,
        runtime_version,
        port,
        free_bytes,
        max_chunk,
        flags,
        log_oldest,
        log_newest,
        runtime32,
        caps,
        image_id,
        svc_abi,
        fw_id,
        boot,
    })
}

pub fn parse_list(body: &[u8]) -> Result<ListPage, Error> {
    let mut c = Cur(body);
    let total = c.u32()?;
    let n = c.u8()?;
    let mut entries = Vec::new();
    for _ in 0..n {
        let path = c.cstr()?;
        let size = c.u32()?;
        let mut hash = [0u8; 32];
        hash.copy_from_slice(c.take(32)?);
        entries.push(Entry { path, size, hash });
    }
    Ok(ListPage { total, entries })
}

/// The body of LIST: `u32 first`, then optionally a prefix and NUL (1 to 159 bytes, no NUL inside; a trailing `/` is allowed).
pub fn list_body(first: u32, prefix: Option<&str>) -> Result<Vec<u8>, Error> {
    let mut b = first.to_be_bytes().to_vec();
    if let Some(p) = prefix {
        if p.is_empty() || p.len() > 159 || p.as_bytes().contains(&0) {
            return Err(Error::Request(format!("not a store prefix: {p:?}")));
        }
        b.extend(p.as_bytes());
        b.push(0);
    }
    Ok(b)
}

pub fn path_body(path: &str) -> Result<Vec<u8>, Error> {
    if !path_ok(path) {
        return Err(Error::Request(format!("not a store path: {path:?}")));
    }
    let mut b = path.as_bytes().to_vec();
    b.push(0);
    Ok(b)
}

/// Most bytes one READ returns (the device caps the reply body at 880 bytes).
pub const READ_MAX: u32 = crate::gen_proto::READ_MAX as u32;
/// The size of a .dkm header (docs/design/digikit-dkm.md).
pub const HEADER_BYTES: u32 = 0xa0;

/// The body of READ: path, NUL, u32 offset, u32 length.
pub fn read_body(path: &str, offset: u32, length: u32) -> Result<Vec<u8>, Error> {
    let mut b = path_body(path)?;
    b.extend(offset.to_be_bytes());
    b.extend(length.to_be_bytes());
    Ok(b)
}

/// The reply of READ: the file size, then the bytes.
pub fn parse_read(body: &[u8]) -> Result<(u32, Vec<u8>), Error> {
    let mut c = Cur(body);
    let size = c.u32()?;
    Ok((size, c.0.to_vec()))
}

pub fn begin_body(path: &str, size: u32, hash: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let mut b = path_body(path)?;
    b.extend(size.to_be_bytes());
    b.extend(hash);
    Ok(b)
}

pub fn data_body(offset: u32, bytes: &[u8]) -> Vec<u8> {
    let mut b = offset.to_be_bytes().to_vec();
    b.extend(bytes);
    b
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_round_trip() {
        for c in -61..=0i8 {
            assert_eq!(Status::from_code(c).code(), c);
        }
        assert_eq!(Status::from_code(-52).name(), "E_FULL");
    }

    #[test]
    fn read_body_and_reply() {
        let b = read_body("modules/a.dkm", 5, 20).unwrap();
        assert_eq!(b, b"modules/a.dkm\0\0\0\0\x05\0\0\0\x14");
        assert!(read_body("a//b", 0, 1).is_err());
        assert_eq!(parse_read(&[0, 0, 1, 0, 7, 8]).unwrap(), (256, vec![7, 8]));
        assert!(parse_read(&[0, 0, 1]).is_err());
    }

    #[test]
    fn full_reply_carries_free_bytes() {
        let m = Message {
            cmd: CMD_BEGIN,
            reply: true,
            seq: 0,
            body: vec![(-52i8) as u8, 0, 0, 1, 0],
        };
        assert_eq!(
            reply_body(&m),
            Err(Error::Device {
                status: Status::Full,
                free_bytes: Some(256)
            })
        );
    }

    #[test]
    fn info_and_list_parse() {
        let mut b = vec![0, 1, 0, 3];
        b.extend(b"dt2-1.17\0");
        b.extend(1024u32.to_be_bytes());
        b.extend(32768u32.to_be_bytes());
        b.push(1);
        let i = parse_info(&b).unwrap();
        assert_eq!(
            (i.port.as_str(), i.free_bytes, i.max_chunk),
            ("dt2-1.17", 1024, 32768)
        );
        assert!(i.safe_mode() && !i.upload_open());
        assert!(parse_info(&b[..b.len() - 1]).is_err());
        assert_eq!((i.log_oldest, i.runtime32, i.caps), (None, None, None));
    }

    #[test]
    fn info_with_a_short_device_id_keeps_its_fields() {
        // a 2-character id in the runtime's 4-byte field: two NULs, then free_bytes
        let mut b = vec![0, 1, 0, 3];
        b.extend(b"xy\0\0");
        b.extend(1024u32.to_be_bytes());
        b.extend(32768u32.to_be_bytes());
        b.push(0);
        let i = parse_info(&b).unwrap();
        assert_eq!(
            (i.port.as_str(), i.free_bytes, i.max_chunk),
            ("xy", 1024, 32768)
        );
    }

    fn info_body(runtime: u16, tail: &[u8]) -> Vec<u8> {
        let mut b = vec![0, 1];
        b.extend(runtime.to_be_bytes());
        b.extend(b"dt2\0");
        b.extend(1024u32.to_be_bytes());
        b.extend(32768u32.to_be_bytes());
        b.push(0);
        b.extend(tail);
        b
    }

    #[test]
    fn info_old_and_new_replies_parse() {
        use crate::gen_proto::CAP_MODULES;
        // an old reply: the log range, no runtime32 or caps
        let mut log = 5u32.to_be_bytes().to_vec();
        log.extend(9u32.to_be_bytes());
        let old = parse_info(&info_body(4, &log)).unwrap();
        assert_eq!((old.log_oldest, old.log_newest), (Some(5), Some(9)));
        assert_eq!((old.runtime32, old.caps), (None, None));
        // a reply that ends after flags
        assert_eq!(parse_info(&info_body(2, &[])).unwrap().log_oldest, None);
        // a new reply
        let mut tail = log.clone();
        tail.extend(0x0002_0000u32.to_be_bytes());
        tail.extend((CAP_LOG | CAP_MODULES).to_be_bytes());
        let new = parse_info(&info_body(0, &tail)).unwrap();
        assert_eq!(
            (new.runtime32, new.runtime()),
            (Some(0x0002_0000), 0x0002_0000)
        );
        assert!(new.has_cap(CAP_LOG) && new.has_cap(CAP_MODULES) && !new.has_cap(CAP_PEEK));
        assert_eq!(new.image_id, None);
        // runtime 0.5.2 appends the image id after the capability bits
        tail.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        let with_id = parse_info(&info_body(0, &tail)).unwrap();
        assert_eq!(with_id.image_id, Some([1, 2, 3, 4, 5, 6, 7, 8]));
        assert_eq!(with_id.caps, new.caps);
        assert_eq!(with_id.svc_abi, None);
    }

    #[test]
    fn the_service_abi_is_read_after_the_image_id_when_the_capability_is_set() {
        let tail = |caps: u32, abi: &[u8]| {
            let mut t = 5u32.to_be_bytes().to_vec();
            t.extend(9u32.to_be_bytes());
            t.extend(0x0005_0000u32.to_be_bytes());
            t.extend(caps.to_be_bytes());
            t.extend([1, 2, 3, 4, 5, 6, 7, 8]);
            t.extend(abi);
            t
        };
        let abi = 0xdead_beefu32.to_be_bytes();
        let on = parse_info(&info_body(0, &tail(CAP_SVC_ABI, &abi))).unwrap();
        assert_eq!(on.svc_abi, Some(0xdead_beef));
        // without the capability, or without the bytes, there is none
        assert_eq!(
            parse_info(&info_body(0, &tail(0, &abi))).unwrap().svc_abi,
            None
        );
        assert_eq!(
            parse_info(&info_body(0, &tail(CAP_SVC_ABI, &[])))
                .unwrap()
                .svc_abi,
            None
        );
    }

    #[test]
    fn the_boot_report_follows_the_card_words_and_orders_boots() {
        let mut t = 5u32.to_be_bytes().to_vec();
        t.extend(9u32.to_be_bytes());
        t.extend(0x0005_0000u32.to_be_bytes());
        t.extend(CAP_SVC_ABI.to_be_bytes());
        t.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        t.extend(0xdead_beefu32.to_be_bytes());
        t.extend([0; 8 + 24]); // card sectors and state, write guard
        let report = |counter: u32, stable: u32| {
            let mut r = t.clone();
            for w in [0x444b_4231u32, 3, counter, 0, 0, stable, 0, 0] {
                r.extend(w.to_be_bytes());
            }
            parse_info(&info_body(0, &r)).unwrap().boot
        };
        let old = report(0, 1).unwrap();
        assert_eq!((old.counter, old.stable), (0, true));
        assert!(!old.is_later_than(&old));
        assert!(report(0, 0).unwrap().is_later_than(&old));
        assert!(report(1, 1).unwrap().is_later_than(&old));
        assert_eq!(parse_info(&info_body(0, &t)).unwrap().boot, None);
    }

    #[test]
    fn the_firmware_identity_follows_the_service_abi_when_its_capability_is_set() {
        let tail = |caps: u32, fw: &[u8]| {
            let mut t = 5u32.to_be_bytes().to_vec();
            t.extend(9u32.to_be_bytes());
            t.extend(0x0005_0000u32.to_be_bytes());
            t.extend(caps.to_be_bytes());
            t.extend([1, 2, 3, 4, 5, 6, 7, 8]);
            t.extend(0xdead_beefu32.to_be_bytes());
            t.extend(fw);
            t
        };
        let fw = [0xd1, 0x5e, 0xa5, 0xe0, 1, 2, 3, 4];
        let on = parse_info(&info_body(0, &tail(CAP_SVC_ABI | CAP_FW_ID, &fw))).unwrap();
        assert_eq!(on.fw_id, Some(fw));
        // without the capability, or without the bytes, there is none
        assert_eq!(
            parse_info(&info_body(0, &tail(CAP_SVC_ABI, &fw)))
                .unwrap()
                .fw_id,
            None
        );
        assert_eq!(
            parse_info(&info_body(0, &tail(CAP_SVC_ABI | CAP_FW_ID, &[])))
                .unwrap()
                .fw_id,
            None
        );
    }

    #[test]
    fn fallback_caps_by_version() {
        let caps = |v: u16| parse_info(&info_body(v, &[])).unwrap().caps();
        assert_eq!(caps(2), 0);
        assert_eq!(caps(4), CAP_LOG | CAP_PEEK | CAP_SELECT | CAP_RESTART);
        assert_eq!(
            caps(0x0100),
            CAP_LOG | CAP_PEEK | CAP_SELECT | CAP_RESTART | CAP_LOGCFG
        );
    }
}
