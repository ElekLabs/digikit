use super::*;

#[test]
fn the_three_digikit_feels_resolve_to_their_constructors_and_a_role_does_not() {
    assert_eq!(curve_of_feel(FEEL_DETENT), Some(TurnCurve::detent()));
    assert_eq!(curve_of_feel(FEEL_CHOICE), Some(TurnCurve::choice(3)));
    assert_eq!(curve_of_feel(FEEL_SWITCH), Some(TurnCurve::switch()));
    assert_eq!(curve_of_feel(0), None);
}
