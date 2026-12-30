//! `Bus`: a named signal carrier between stages, and the format it carries.

/// The sample format of a bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Q31,
    Q23,
    F32,
}

impl Format {
    /// The format named so in device data.
    pub fn from_name(name: &str) -> Option<Format> {
        match name {
            "q31" => Some(Format::Q31),
            "q23" => Some(Format::Q23),
            "f32" => Some(Format::F32),
            _ => None,
        }
    }
}

/// How the channels of a bus are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One buffer per channel.
    Planar,
    /// Frames of all channels.
    Interleaved,
    /// One lane per voice or track: the layout an insert on a track needs.
    Lanes,
}

impl Layout {
    /// The layout named so in device data.
    pub fn from_name(name: &str) -> Option<Layout> {
        match name {
            "planar" => Some(Layout::Planar),
            "interleaved" => Some(Layout::Interleaved),
            "lanes" => Some(Layout::Lanes),
            _ => None,
        }
    }
}

/// A bus: its id, format, layout and channel count. Frames per block belong to the whole chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bus<'a> {
    id: &'a str,
    format: Format,
    layout: Layout,
    channels: u8,
}

impl<'a> Bus<'a> {
    pub(crate) const EMPTY: Bus<'static> = Bus::new("", Format::Q31, Layout::Planar, 0);

    pub const fn new(id: &'a str, format: Format, layout: Layout, channels: u8) -> Bus<'a> {
        Bus {
            id,
            format,
            layout,
            channels,
        }
    }

    pub const fn id(&self) -> &'a str {
        self.id
    }

    pub const fn format(&self) -> Format {
        self.format
    }

    pub const fn layout(&self) -> Layout {
        self.layout
    }

    pub const fn channels(&self) -> u8 {
        self.channels
    }
}
