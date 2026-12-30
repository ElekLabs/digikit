use super::ShortNames;

#[test]
fn a_path_is_dropped_where_what_is_left_names_one_function() {
    let names = [
        "dsp.stage.fn.voice_driver",
        "cf.draw.fn.rect",
        "dsp.stage.fn.divide",
        "dsp.master.fn.divide",
        "dsp.stage.fn.level",
        "level",
        "Card::open",
        "dsp.stage.voice",
    ]
    .map(String::from);
    let short = ShortNames::of(&names);

    let table = [
        ("dsp.stage.fn.voice_driver", Some("voice_driver")),
        ("cf.draw.fn.rect", Some("rect")),
        // two functions would read the same
        ("dsp.stage.fn.divide", None),
        ("dsp.master.fn.divide", None),
        // another function has that name
        ("dsp.stage.fn.level", None),
        ("Card::open", None),
        ("dsp.stage.voice", None),
    ];
    for (name, expected) in table {
        assert_eq!(short.get(name), expected, "{name}");
    }
}
