use super::fixture::{stores, Made};
use super::*;
use dkrt_abi::declared::unit_kind;

const MACHINES: Made = Made {
    owner: 1,
    unit_kind: unit_kind::MACHINE,
    first: 100,
};
const EFFECTS: Made = Made {
    owner: 1,
    unit_kind: unit_kind::EFFECT,
    first: 200,
};

#[test]
fn the_row_comes_from_the_service_that_holds_it() {
    let stores = stores(&[MACHINES, EFFECTS]);
    let mut at = ParameterPlace {
        owner: 1,
        unit_kind: unit_kind::EFFECT as u8,
        unit: 0,
        in_unit: 1,
        in_kind: 1,
    };
    let mut range = ParameterRange::default();
    let got = stores.row_code(&at, Some(Track(16)), &mut range);
    assert_eq!(got, Ok(RowCode(201)));
    at.owner = 2;
    let missing = stores.row_code(&at, None, &mut range);
    assert_eq!(missing, Err(E_NOT_FOUND));
}
