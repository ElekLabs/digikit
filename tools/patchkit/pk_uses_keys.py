"""The keys of the `[uses.<device>]` tables of a module.toml: the name of the pool a module claims, `<service>.<name>` (docs/plans/extensibility.md section 11).

The names are those of `[records.resources]` in sdk/sdk.toml (owner and pool). A key has a dot, so a file writes it quoted: `"machines.types" = 1`.
"""

PARAM_ROWS = "machines.param_rows"
PAGE_ROWS = "machines.page_rows"
ARENA = "core.arena"
VOICE_COST = "machines.voice_cost"
FX_COST = "fx.cost"
FX_PARAM_ROWS = "fx.param_rows"
FX_SEND_ROWS = "fx.send_rows"

# the counts one device's emulated run commits (the machine types follow from the records, so they are not written), and the arena bytes of its record block
COUNTED = (PARAM_ROWS, PAGE_ROWS, ARENA)

# the rows of an effect module's knobs and send knobs, from the `MODULE_FX_ROWS` event of its commit; written only for a module that declares an effect with a page
FX_ROWS = (FX_PARAM_ROWS, FX_SEND_ROWS)

# the `patchkit-tools uses set` flag that carries each measured cost
COST_FLAGS = {VOICE_COST: "--dsp-cost-voice", FX_COST: "--dsp-cost-fx"}

# the counts of `patchkit records --json`, by the pool each is a claim on
RECORD_COUNTS = {
    "param_rows": PARAM_ROWS,
    "page_rows": PAGE_ROWS,
}


def line(key: str, value: int) -> str:
    """The line of a count in a `[uses.<device>]` table."""
    return f'"{key}" = {int(value)}'
