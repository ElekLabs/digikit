use super::*;
use crate::resource::ImageTable;

const TABLES: &[ImageTable<'static>] = &[
    ImageTable::new("rows", "dx", "rows", 1),
    ImageTable::new("two.places", "dx", "rows", 1),
];

fn read(value: &str) -> Result<Limit, toml::de::Error> {
    #[derive(Deserialize)]
    struct Doc {
        limit: Limit,
    }
    toml::from_str::<Doc>(&format!("limit = {value}")).map(|d| d.limit)
}

fn device(name: &str) -> Limit {
    Limit::Device(name.into())
}

#[test]
fn a_limit_is_a_number_a_device_name_or_a_chain_place() {
    for (text, shown) in [
        ("8", "8"),
        ("\"device:lab.widgets\"", "device:lab.widgets"),
        ("\"chain:slots.send\"", "chain:slots.send"),
    ] {
        assert_eq!(read(text).unwrap().to_string(), shown);
    }
    for bad in [
        "\"table:rows\"",
        "\"profile:rows\"",
        "\"init\"",
        "\"device:Rows\"",
        "\"chain:slots.none\"",
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_number_is_itself() {
    assert_eq!(Limit::Number(8).source(TABLES).unwrap(), Source::Number(8));
}

#[test]
fn a_platform_table_of_the_name_is_read_first() {
    assert_eq!(
        device("rows").source(TABLES).unwrap(),
        Source::Table("rows")
    );
}

#[test]
fn a_platform_key_is_read_from_the_image_profile() {
    assert_eq!(
        device("machine_rows").source(TABLES).unwrap(),
        Source::Profile("machine_rows")
    );
    // in every image's profile since it has pools, derived or not
    assert_eq!(
        device("dsp_voices").source(TABLES).unwrap(),
        Source::Profile("dsp_voices")
    );
}

#[test]
fn a_number_no_flashed_image_has_is_written_into_the_file() {
    for name in ["lab.widgets", "sample_clients"] {
        assert_eq!(device(name).source(TABLES).unwrap(), Source::Packed(name));
    }
}

#[test]
fn a_chain_place_is_read_from_the_image_profile() {
    let l = Limit::Chain(ChainPlace::parse("slots.total").unwrap());
    assert_eq!(l.source(TABLES).unwrap(), Source::Profile("fx_slots"));
}

#[test]
fn a_name_in_two_places_is_refused() {
    let e = device("two.places").source(TABLES).unwrap_err().0;
    assert!(e.contains("two places"), "{e}");
}

#[test]
fn the_number_on_a_device() {
    let numbers = DeviceLimits::new("dx", "x.toml", [("fx_slots", 3), ("lab.widgets", 5)]);
    let chain = Limit::Chain(ChainPlace::parse("slots.total").unwrap());
    assert_eq!(chain.on(&numbers), Some(3));
    assert_eq!(device("lab.widgets").on(&numbers), Some(5));
    assert_eq!(device("fx_param_rows").on(&numbers), None);
}
