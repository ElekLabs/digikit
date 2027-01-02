use super::*;
use std::vec::Vec;

/// The port as the DSP sees it: the data halves, and how often the status was read before it said ready.
#[derive(Default)]
struct Port {
    halves: Vec<u16>,
    commands: u32,
    busy: u32,
    reads: u32,
}

impl Lp0Port for Port {
    fn command(&mut self, value: u16) {
        assert_eq!(value, 0x80);
        self.commands += 1;
    }
    fn status(&mut self) -> u16 {
        self.reads += 1;
        u16::from(self.reads > self.busy)
    }
    fn data(&mut self, value: u16) {
        self.halves.push(value);
    }
}

#[test]
fn a_word_goes_out_last_byte_first_each_byte_strobed() {
    let mut port = Port::default();
    assert!(send_frame(
        &mut port,
        0x0403_0201,
        &[0x11, 0x22, 0x33, 0x44]
    ));
    // the tag leaves least significant byte first, the page's words as they lie, last byte first
    assert_eq!(
        port.halves[..8],
        [0x0180, 0x0100, 0x0280, 0x0200, 0x0380, 0x0300, 0x0480, 0x0400]
    );
    assert_eq!(port.halves[8..10], [0x4480, 0x4400]);
    assert_eq!(port.halves[14..], [0x1180, 0x1100]);
    assert_eq!(port.commands, 2);
}

#[test]
fn a_port_that_never_gets_ready_gives_the_frame_up() {
    let mut port = Port {
        busy: u32::MAX,
        ..Port::default()
    };
    assert!(!send_frame(&mut port, 1, &[0; 8]));
    assert_eq!((port.reads, port.halves.len()), (POLLS, 0));
}
