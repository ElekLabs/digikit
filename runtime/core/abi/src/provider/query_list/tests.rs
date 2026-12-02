use super::*;
extern crate std;
use std::vec::Vec;

fn items() -> [ListItem<'static>; 3] {
    [
        ListItem {
            key: 7,
            kind: 1,
            consumer: 2,
            body: &[],
        },
        ListItem {
            key: 8,
            kind: 2,
            consumer: 0,
            body: &[9, 9, 9],
        },
        ListItem {
            key: 9,
            kind: 1,
            consumer: 3,
            body: &[1, 2, 3, 4],
        },
    ]
}

fn page(req: ListRequest, room: usize) -> (Result<usize, Status>, std::vec::Vec<u8>) {
    let mut buf = std::vec![0u8; room];
    let r = ListReply::new(&mut buf)
        .unwrap()
        .fill(&req, items().into_iter());
    (r, buf)
}

#[test]
fn a_request_round_trips_and_a_short_one_is_refused() {
    let r = ListRequest {
        kind: 3,
        cursor: 0x0102,
    };
    assert_eq!(ListRequest::parse(&r.to_bytes()), Ok(r));
    assert_eq!(ListRequest::parse(&[0, 1, 2]), Err(E_CONTRACT));
}

#[test]
fn a_list_gives_every_item_with_its_consumer_and_padded_body() {
    let (n, buf) = page(
        ListRequest {
            kind: ANY_KIND,
            cursor: 0,
        },
        64,
    );
    let n = n.unwrap();
    assert_eq!(n, 4 + 12 + (12 + 4) + (12 + 4));
    let it = ListItems::parse(&buf[..n]).unwrap();
    assert_eq!(it.next_cursor(), CURSOR_END);
    let got: Vec<_> = it
        .map(|i| (i.key, i.kind, i.consumer, i.body.len()))
        .collect();
    assert_eq!(got, [(7, 1, 2, 0), (8, 2, 0, 3), (9, 1, 3, 4)]);
}

#[test]
fn a_kind_filters_the_items() {
    let (n, buf) = page(ListRequest { kind: 1, cursor: 0 }, 64);
    let keys: Vec<_> = ListItems::parse(&buf[..n.unwrap()])
        .unwrap()
        .map(|i| i.key)
        .collect();
    assert_eq!(keys, [7, 9]);
}

#[test]
fn a_full_buffer_ends_a_page_and_the_cursor_continues_it() {
    // room for the header and the first two items only
    let (n, buf) = page(
        ListRequest {
            kind: ANY_KIND,
            cursor: 0,
        },
        4 + 12 + 16,
    );
    let it = ListItems::parse(&buf[..n.unwrap()]).unwrap();
    assert_eq!(it.next_cursor(), 2);
    assert_eq!(it.map(|i| i.key).collect::<Vec<_>>(), [7, 8]);
    let (n, buf) = page(
        ListRequest {
            kind: ANY_KIND,
            cursor: 2,
        },
        64,
    );
    let it = ListItems::parse(&buf[..n.unwrap()]).unwrap();
    assert_eq!(it.next_cursor(), CURSOR_END);
    assert_eq!(it.map(|i| i.key).collect::<Vec<_>>(), [9]);
}

#[test]
fn a_buffer_that_holds_no_item_is_too_big_for_the_reply() {
    assert_eq!(
        page(
            ListRequest {
                kind: ANY_KIND,
                cursor: 0
            },
            8
        )
        .0,
        Err(E_TOO_BIG)
    );
    let mut tiny = [0u8; 2];
    assert!(ListReply::new(&mut tiny).is_err());
}
