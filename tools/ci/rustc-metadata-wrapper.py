#!/usr/bin/env python3
import sys, os, hashlib

a = sys.argv[1:]
rustc, args = a[0], a[1:]
if (
    "--crate-name" in args
    and any(x.startswith("metadata=") for x in args)
    and "--target" in args
):
    keep = []
    i = 0
    ext = []
    while i < len(args):
        x = args[i]
        if x == "-C" and args[i + 1].startswith(("metadata=", "extra-filename=")):
            i += 2
            continue
        if x in ("--out-dir", "-L", "--target", "--emit"):
            i += 2
            continue
        if x == "--extern":
            ext.append(args[i + 1].split("=")[0])
            i += 2
            continue
        if x.startswith(
            ("-Zcodegen-backend", "--error-format", "--json")
        ) or x.endswith(".rs"):
            i += 1
            continue
        keep.append(x)
        i += 1
    h = hashlib.sha256(
        repr(
            (
                keep,
                sorted(ext),
                os.environ.get("CARGO_PKG_NAME"),
                os.environ.get("CARGO_PKG_VERSION"),
                os.environ.get("CARGO_CRATE_NAME"),
            )
        ).encode()
    ).hexdigest()[:16]
    args = [("metadata=" + h if x.startswith("metadata=") else x) for x in args]
os.execv(rustc, [rustc] + args)
