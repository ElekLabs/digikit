//! `listen` and `open` against ports of the system's MIDI that this test makes itself. A virtual output, which the system lists as an
//! input, proves the path from a port to the messages the MIDI Controller forwards, and that a port that closes leaves the list of inputs
//! (how the app sees it go). A virtual pair of one name stands for a device: what `open` sends arrives there whole and in order.

#[cfg(unix)]
#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "virtual MIDI ports are only relied on with CoreMIDI (macOS); ALSA needs a sequencer device that build machines lack"
)]
fn a_virtual_port_is_heard_in_order_and_then_gone() {
    use std::time::{Duration, Instant};

    use midir::MidiOutput;
    use midir::os::unix::VirtualOutput;

    let name = format!("dkmidi test {}", std::process::id());
    let has = |name: &str| {
        dkmidi::inputs("dkmidi test")
            .unwrap()
            .iter()
            .any(|n| n == name)
    };
    let mut out = MidiOutput::new("dkmidi test source")
        .unwrap()
        .create_virtual(&name)
        .unwrap();
    assert!(has(&name), "the virtual port is listed as an input");
    let listening = dkmidi::listen("dkmidi test", &name).unwrap();

    // a CC, a note on and off, and an NRPN; the SysEx between them is not passed on
    let sent: [&[u8]; 8] = [
        &[0xB0, 74, 40],
        &[0x90, 60, 100],
        &[0xF0, 0x7D, 1, 0xF7],
        &[0x80, 60, 0],
        &[0xB0, 99, 1],
        &[0xB0, 98, 20],
        &[0xB0, 6, 64],
        &[0xB0, 38, 5],
    ];
    for message in sent {
        out.send(message).unwrap();
    }
    let expected: Vec<Vec<u8>> = sent
        .iter()
        .filter(|m| m[0] != 0xF0)
        .map(|m| m.to_vec())
        .collect();
    let mut got = Vec::new();
    {
        let rx = listening.rx.lock().unwrap();
        while got.len() < expected.len() {
            let more = dkmidi::recv_waiting(&rx, Duration::from_secs(2)).expect("the port is open");
            assert!(!more.is_empty(), "nothing more after {got:02x?}");
            got.extend(more);
        }
    }
    assert_eq!(got, expected);

    out.close();
    let until = Instant::now() + Duration::from_secs(5);
    while has(&name) {
        assert!(Instant::now() < until, "the closed port is still listed");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "virtual MIDI ports are only relied on with CoreMIDI (macOS); ALSA needs a sequencer device that build machines lack"
)]
fn what_is_sent_to_a_port_arrives_in_order_with_every_message_whole() {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use midir::os::unix::{VirtualInput, VirtualOutput};
    use midir::{Ignore, MidiInput, MidiOutput};

    let name = format!("dkmidi test device {}", std::process::id());
    let (tx, rx) = channel::<Vec<u8>>();
    let mut input = MidiInput::new("dkmidi test device").unwrap();
    input.ignore(Ignore::None);
    let _receives = input
        .create_virtual(&name, move |_, bytes, _| drop(tx.send(bytes.to_vec())), ())
        .unwrap();
    let _sends = MidiOutput::new("dkmidi test device")
        .unwrap()
        .create_virtual(&name)
        .unwrap();
    let mut device = dkmidi::open("dkmidi test", &name).unwrap();

    // a note and a control change between two SysEx messages, one of them longer than a USB packet
    let mut long = vec![0xF0];
    long.extend((0..600u32).map(|i| (i % 128) as u8));
    long.push(0xF7);
    let sent = [
        long,
        vec![0x90, 60, 100],
        vec![0xF0, 0x7D, 1, 0xF7],
        vec![0x80, 60, 0],
    ];
    for message in &sent {
        device.send(message).unwrap();
    }
    let expected = sent.concat();
    let mut got = Vec::new();
    while got.len() < expected.len() {
        got.extend(rx.recv_timeout(Duration::from_secs(2)).expect("more bytes"));
    }
    assert_eq!(got, expected);
}

#[cfg(not(unix))]
#[test]
#[ignore = "this system has no virtual MIDI ports"]
fn what_is_sent_to_a_port_arrives_in_order_with_every_message_whole() {}

#[cfg(not(unix))]
#[test]
#[ignore = "this system has no virtual MIDI ports"]
fn a_virtual_port_is_heard_in_order_and_then_gone() {}
