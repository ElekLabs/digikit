"""`pk_committed`: the gallery and `[uses]` counts from committed rows (the output of `patchkit records --json`)."""

from tools.patchkit import pk_committed

PARAM = 0x80000000


def device(knobs, pages):
    return {
        "commit": {"size": 224},
        "records": {
            "counts": {"machine_rows": 1, "param_rows": 2, "page_rows": len(pages)},
            "machines": [
                {
                    "type": 7,
                    "clone_of": 0,
                    "own_dsp": 1,
                    "level": 10,
                    "knobs": knobs,
                    "name": "Tone",
                    "short": "TN",
                }
            ],
            "params": [
                {
                    "slot": 1,
                    "template": 204,
                    "min": 0,
                    "max": 100,
                    "default": 5,
                    "name": "Cut off",
                    "short": "CUT",
                },
                {
                    "slot": 2,
                    "template": 204,
                    "min": 0,
                    "max": 9,
                    "default": 1,
                    "name": "Cut off",
                    "short": "CT2",
                },
            ],
            "pages": pages,
            "effects": [],
        },
    }


def test_knobs_follow_the_codes_and_a_page_device_reads_its_page():
    machine_row = device([0xCA, PARAM, PARAM | 1, 0, 0, 0, 0, 0], [])
    page_row = device(
        [0] * 8,
        [
            {
                "type": 7,
                "knobs": [0, PARAM, 0, 0, 0, 0, 0, 0],
                "name": "T",
                "title": "Tone",
            }
        ],
    )
    models = {
        "dt2": {"slot_base": 0, "count": 8, "to": "machine"},
        "dn2": {"slot_base": 25, "count": 8, "to": "page"},
    }
    declared = "# ids\nmachine tone\nparameter tone cut\nparameter - mode\nparameter tone res\n"
    g = pk_committed.gallery(
        "a/tone",
        ["tone"],
        pk_committed.knob_ids(declared, ["tone"]),
        {"dt2": machine_row, "dn2": page_row},
        models,
    )
    # the ids are the declared ones; the two knobs have one label
    assert [p["id"] for p in g["params"]["dt2"]] == ["cut", "res"]
    dt2 = g["machines"][0]["devices"]["dt2"]
    assert dt2["knobs"][:3] == [
        {"slot": 0, "stock": 0xCA},
        {"slot": 1, "param": "cut"},
        {"slot": 2, "param": "res"},
    ]
    assert len(dt2["knobs"]) == 8 and dt2["page"] is None
    dn2 = g["machines"][0]["devices"]["dn2"]
    assert dn2["knobs"] == [
        None,
        {"slot": 26, "param": "cut"},
    ]  # trailing empty knobs dropped
    assert dn2["page"] == {"name": "T", "title": "Tone"}


def test_uses_is_one_table_per_device():
    a, b = device([0] * 8, []), device([0] * 8, [])
    b["records"]["counts"] = {"machine_rows": 1, "param_rows": 9, "page_rows": 2}
    assert pk_committed.uses({"dt2": a, "dn2": b}) == {
        "dt2": {
            "machines.param_rows": a["records"]["counts"]["param_rows"],
            "machines.page_rows": a["records"]["counts"]["page_rows"],
            "core.arena": 224,
        },
        "dn2": {
            "machines.param_rows": 9,
            "machines.page_rows": 2,
            "core.arena": 224,
        },
    }


def test_an_effect_module_claims_the_rows_its_init_declared():
    fx, machine = device([0] * 8, []), device([0] * 8, [])
    fx["fxRows"] = {"paramRows": 4, "sendRows": 1}
    uses = pk_committed.uses({"a": fx, "b": machine})
    assert uses["a"]["fx.param_rows"] == 4
    assert uses["a"]["fx.send_rows"] == 1
    # a module without an effect page has no fx claim, so its module.toml gets no fx lines
    assert not [k for k in uses["b"] if k.startswith("fx.")]
