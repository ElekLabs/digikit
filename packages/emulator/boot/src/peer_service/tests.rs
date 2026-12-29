use super::*;
use emmc_card::Card;
use machine::{Board, CompletionPolicy, Time, TimerPolicy};
use periph::peer::{BOOT_IRQ4, PCLRR_A, PPDSDR_A};
use periph::peer_wire::{Geometry, PeerWireModel, VERSION};

const MAILBOX: u32 = 0x600;
const FILL: u32 = 0xBEEF_BEEF;

/// A link-mode board whose MAIN can take IRQ4, with the stock fill of the mailbox that the device file names.
fn link_bus() -> (LoggingBus<false>, Cpu) {
    let mut board = Board::new(
        Card::default(),
        Default::default(),
        CompletionPolicy::Oracle,
    );
    for page in [MAIN_LOAD, STACK - 1] {
        board
            .map_zeroed_ram_page(page & !(PAGE as u32 - 1))
            .unwrap();
    }
    board.enable_peer(true).unwrap();
    board.use_peer_wire_model(
        PeerWireModel::new(Geometry {
            tracks: 8,
            voice_types: 4,
            voice_stride: 0x4000,
            voice_code_bytes: 0x2000,
            pool_entries: 16,
            heap_bytes: 64_931_840,
        }),
        MAILBOX,
    );
    board.peer_mut().unwrap().window_fill = Some((MAILBOX, 8, FILL));
    board.attach_time(Time::new(TimerPolicy::Oracle, vec![0], 132_000_000.0));
    board.write8(0xfc04_8040 + 4, 4).unwrap(); // INTC0 source 4 (IRQ4), level 4
    board
        .write32(MAIN_LOAD + 4 * u32::from(PEER_IRQ4_VECTOR), ENTRY)
        .unwrap();
    let mut cpu = Cpu::default();
    cpu.ctrl.vbr = MAIN_LOAD;
    cpu.a[7] = STACK;
    let mut bus = LoggingBus::new(board, true, true, 160, ENTRY);
    bus.write8(EPORT_EPIER, 0x10).unwrap();
    (bus, cpu)
}

/// The audio frames start before the boot handshake ends, and the stock fill is stored at IRQ4 #1: the receiver's words must come after both,
/// or MAIN sees no peer for the whole session.
#[test]
fn the_link_model_announces_itself_after_the_handshake_and_the_stock_fill_does_not_wipe_it() {
    let (mut bus, mut cpu) = link_bus();
    for edge in 0..BOOT_IRQ4 {
        let (port, value) = if edge % 2 == 0 {
            (PPDSDR_A, 0x10)
        } else {
            (PCLRR_A, 0xef)
        };
        bus.board.peer_mut().unwrap().gpio_write(port, value, 0);
    }
    bus.board.run_peer_wire_model().unwrap();
    for irq4 in 1..=BOOT_IRQ4 {
        cpu.sr = 0x2000;
        assert!(
            service_peer(&mut bus, &mut cpu, u64::MAX).unwrap(),
            "IRQ4 #{irq4}"
        );
        if irq4 < BOOT_IRQ4 {
            bus.board.run_peer_wire_model().unwrap();
            assert_eq!(bus.board.peer_window_load(MAILBOX, 4), Some(FILL));
        }
    }
    bus.board.run_peer_wire_model().unwrap();
    assert_eq!(bus.board.peer_window_load(MAILBOX, 4), Some(VERSION));
    assert_eq!(
        bus.board.peer_window_load(MAILBOX + 4, 4),
        bus.board.peer_window_load(MAILBOX + 8, 4),
        "no request is open"
    );
}
