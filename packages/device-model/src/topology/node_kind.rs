//! [`NodeKind`]: what the step of a node does to the sound.

macro_rules! node_kinds {
    ($($(#[$mark:meta])? $variant:ident = $name:literal,)*) => {
        /// What the step of a node does. A closed set: a reader that shows each kind can be complete.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum NodeKind {
            $($(#[$mark])? $variant,)*
        }

        impl NodeKind {
            pub const ALL: &[NodeKind] = &[$(NodeKind::$variant,)*];

            /// The word of a chain file and of the generated files.
            pub fn name(self) -> &'static str {
                match self {
                    $(NodeKind::$variant => $name,)*
                }
            }

            pub fn from_name(word: &str) -> Option<NodeKind> {
                NodeKind::ALL.iter().copied().find(|k| k.name() == word)
            }
        }
    };
}

node_kinds! {
    #[default]
    Machine = "machine",
    BitReduction = "bit_reduction",
    Overdrive = "overdrive",
    SampleRateReduction = "sample_rate_reduction",
    DcFilter = "dc_filter",
    BaseWidth = "base_width",
    Filter = "filter",
    Amp = "amp",
    Pan = "pan",
    Level = "level",
    Chorus = "chorus",
    Delay = "delay",
    Reverb = "reverb",
    Effect = "effect",
    Mixer = "mixer",
    Compressor = "compressor",
    Generator = "generator",
    Noise = "noise",
    Input = "input",
    Output = "output",
    Usb = "usb",
}
