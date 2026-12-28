//! `listen` against a real port of the system's MIDI: a virtual output, which the system lists as an input. It proves the path from a
//! port to the messages the MIDI Controller forwards, and that a port that closes leaves the list of inputs (how the app sees it go).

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

    drop(out.close());
    let until = Instant::now() + Duration::from_secs(5);
    while has(&name) {
        assert!(Instant::now() < until, "the closed port is still listed");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(not(unix))]
#[test]
#[ignore = "this system has no virtual MIDI ports"]
fn a_virtual_port_is_heard_in_order_and_then_gone() {}
