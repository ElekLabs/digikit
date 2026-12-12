# Tube

A valve stage for the Digitakt II master or a send, in the spirit of the valve output of the classic grooveboxes. Put it last on the master
to give every track the same warm, gritty glue.

| Knob | Name | What it does |
| --- | --- | --- |
| GAIN | Drive into the valve | Low: warm and a little fuller. Up: the curve bends harder; quiet sounds come up, peaks are held, and even harmonics add the valve grit. |
| LEV | Output level | 1.00 keeps the level of a clean signal; turn it down when GAIN makes things louder. |
| MIX | Dry / wet | The framework's blend. |

The curve is asymmetric (a bias of 0.2 into s / (1 + |s|)), followed by a 10 Hz DC blocker, so it adds even harmonics without an offset.
