#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Exports a corpus's LaTeX or AsciiMath sources as conversion documents.

plurimath owns those conversions (the boundary logifos-rs#94 records): the
LaTeX and AsciiMath ports parse their notation into plurimath's common
`{class, fields}` model, the vocabulary logifos's wire mirrors. This script
feeds every source of a fetched corpus's manifest to plurimath's native
facade over its C ABI and writes a derived corpus under `--out`:
`manifest.json` plus one document per case, which logifos-corpus grades as
any other manifest. A converted case is

    {"formula": <model>, "formula_contract": {origin, revision, schema_path, sha256}}

(`formula_wire`: it enters the pipeline at layout); a case plurimath refuses
is

    {"refused": <plurimath's error>}

(`conversion_refused`: a typed refusal at the `conversion` stage), so the
derived corpus keeps every case of the source corpus.

    python3 scripts/export-formula-wire.py \\
        --facade /path/to/libplurimath_facade.dylib \\
        --plurimath-rs /path/to/plurimath-rs --out corpus/reference/katex-wire
    cargo run -p logifos-corpus -- corpus/reference/katex-wire/manifest.json \\
        --font <font file> --sha256 <its hash in corpus/fonts.json>

A wire refusal's `detail` in that report names the class and the position
the engine's wire could not carry: the gaps of the boundary.

The contract identity written into every document is the engine's pinned
one. The script refuses a checkout whose contract definition is not the
pinned bytes, and a facade library older than the checkout it is said to be
built from; the manifest records what it verified under `boundary`. Build
the facade from its own checkout (`cargo build --release -p
plurimath-facade`). Nothing here reads a network or writes inside either
checkout. A case is its source text only: the other keys of a screenshotter
row (`display`, `macros`, `pre`, `post`, ...) are not converted.
"""
import argparse
import ctypes
import datetime
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = "export-formula-wire"
# The input kinds that are a notation plurimath parses, by its format name.
NOTATIONS = {"latex": "latex", "asciimath": "asciimath"}
# Characters a case id may carry: it names the derived document.
ID = re.compile(r"[A-Za-z0-9_./-]+")


def fail(message):
    sys.exit(f"{TOOL}: {message}")


def sha256_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def git(checkout, *arguments):
    result = subprocess.run(
        ["git", "-C", str(checkout), *arguments], capture_output=True, text=True
    )
    if result.returncode != 0:
        fail(f"git {' '.join(arguments)} failed in {checkout}: {result.stderr.strip()}")
    return result.stdout.strip()


def pinned_contract():
    """The engine's formula contract identity, from the pin that asserts it."""
    source = (ROOT / "crates/logifos-model/src/wire.rs").read_text(encoding="utf-8")
    pin = re.search(
        r"pub const FORMULA_CONTRACT: ContractPin = ContractPin \{(.*?)\n\};", source, re.S
    )
    if not pin:
        fail("FORMULA_CONTRACT not found in logifos-model")
    fields = dict(re.findall(r'(\w+): "([^"]*)"', pin.group(1)))
    return {
        "origin": fields["origin"],
        "revision": fields["revision"],
        "schema_path": fields["definition_path"],
        "sha256": fields["sha256"],
    }


class Facade:
    """plurimath's C ABI: one JSON request in, one owned JSON reply out."""

    def __init__(self, library):
        try:
            self.lib = ctypes.CDLL(str(library))
            self.lib.plurimath_facade_abi_version.restype = ctypes.c_uint32
            self.lib.plurimath_facade_json.restype = ctypes.c_void_p
            self.lib.plurimath_facade_json.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
            self.lib.plurimath_facade_free.argtypes = [ctypes.c_void_p]
        except (OSError, AttributeError) as error:
            fail(f"{library} is not a plurimath facade library: {error}")
        self.abi = self.lib.plurimath_facade_abi_version()
        if self.abi != 1:
            fail(f"plurimath facade ABI {self.abi} is not 1")

    def parse(self, notation, source):
        request = json.dumps(
            {"op": "parse", "format": notation, "input": source, "options": {}}
        ).encode()
        pointer = self.lib.plurimath_facade_json(request, len(request))
        if not pointer:
            fail("the facade returned no reply")
        try:
            return json.loads(ctypes.string_at(pointer))
        finally:
            self.lib.plurimath_facade_free(pointer)


def boundary(library, checkout, contract):
    """What the receipt states about the conversion, each item verified."""
    if not library.is_file():
        fail(f"{library} is not a file")
    definition = checkout / contract["schema_path"]
    if not definition.is_file() or sha256_file(definition) != contract["sha256"]:
        fail(
            f"{definition} is not the pinned contract definition;"
            " re-pin FORMULA_CONTRACT before exporting"
        )
    revision = git(checkout, "rev-parse", "HEAD")
    committed = datetime.datetime.fromtimestamp(
        int(git(checkout, "log", "-1", "--format=%ct", "HEAD")), datetime.timezone.utc
    )
    built = datetime.datetime.fromtimestamp(library.stat().st_mtime, datetime.timezone.utc)
    if committed > built:
        fail(
            f"the checkout is at {revision[:12]} (committed {committed:%Y-%m-%d}), newer"
            f" than the facade library (built {built:%Y-%m-%d}): rebuild it with"
            " `cargo build --release -p plurimath-facade`, or pass the checkout it"
            " was built from"
        )
    return {
        "plurimath_rs_revision": revision,
        "plurimath_rs_dirty": bool(git(checkout, "status", "--porcelain")),
        "facade_library_sha256": sha256_file(library),
        "facade_library_built": built.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "facade_abi_version": 1,
    }


def cases_of(corpus_dir):
    """The manifest's cases, when they are all one notation's own sources."""
    path = corpus_dir / "manifest.json"
    if not path.is_file():
        fail(f"{path} is missing: regenerate it (cargo run -p logifos-corpus -- --reference)")
    cases = json.loads(path.read_text(encoding="utf-8"))["cases"]
    kinds = sorted({case.get("input_kind") for case in cases})
    if len(kinds) != 1 or kinds[0] not in NOTATIONS:
        fail(f"the corpus carries {', '.join(kinds)} cases, which are no notation's sources")
    if len({case["path"] for case in cases}) != len(cases):
        fail(
            "cases share a source file: regenerate the manifest"
            " (cargo run -p logifos-corpus -- --reference)"
        )
    for case in cases:
        if not ID.fullmatch(case["id"]):
            fail(f"case id {case['id']!r} cannot name a document")
    return kinds[0], cases


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[1])
    parser.add_argument("--facade", required=True, type=Path, help="the built plurimath facade library")
    parser.add_argument("--plurimath-rs", required=True, type=Path, help="the checkout the facade was built from")
    parser.add_argument("--corpus", default="katex", help="a fetched corpus id under corpus/reference (default: katex)")
    parser.add_argument("--out", required=True, type=Path, help="the derived corpus directory to write")
    args = parser.parse_args()
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", args.corpus):
        fail(f"{args.corpus!r} is not a corpus id")

    contract = pinned_contract()
    receipt = boundary(args.facade, args.plurimath_rs, contract)
    facade = Facade(args.facade)
    kind, cases = cases_of(ROOT / "corpus/reference" / args.corpus)
    notation = NOTATIONS[kind]

    args.out.mkdir(parents=True, exist_ok=True)
    written = []
    for case in cases:
        source = (ROOT / "corpus/reference" / args.corpus / case["path"]).read_bytes()
        if hashlib.sha256(source).hexdigest() != case["sha256"]:
            fail(f"{case['id']}: the source does not match the manifest's hash")
        reply = facade.parse(notation, source.decode("utf-8"))
        converted = reply.get("ok") is True and isinstance(reply.get("model"), dict)
        document = (
            {"formula": reply["model"], "formula_contract": contract}
            if converted
            else {"refused": reply.get("error")}
        )
        path = args.out / f"{case['id'].replace('/', '__')}.json"
        path.write_text(
            json.dumps(document, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8"
        )
        written.append(
            {
                "id": case["id"],
                "input_kind": "formula_wire" if converted else "conversion_refused",
                "path": path.name,
                "sha256": sha256_file(path),
                "font_sha256": None,
                "source_sha256": case["sha256"],
            }
        )
    fetched = ROOT / "corpus/reference" / args.corpus / ".fetched"
    manifest = {
        "format_version": 1,
        "derived_by": f"scripts/{TOOL}.py",
        "source_corpus": {
            "id": args.corpus,
            "revision": fetched.read_text(encoding="utf-8").strip() if fetched.is_file() else None,
        },
        "notation": notation,
        "boundary": receipt,
        "formula_contract": contract,
        "counts": {
            name: sum(1 for case in written if case["input_kind"] == name)
            for name in ("formula_wire", "conversion_refused")
        },
        "cases": written,
    }
    (args.out / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    # The grader's fetched check reads the derived directory's own
    # .fetched; it carries the plurimath revision the boundary was built
    # from (sources.json pins the same revision).
    (args.out / ".fetched").write_text(
        receipt["plurimath_rs_revision"] + "\n", encoding="utf-8"
    )
    print(json.dumps(manifest["counts"]))


if __name__ == "__main__":
    main()
