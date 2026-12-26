#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Publishes the per-document refusal list beside the reference scoreboard.

Reads `corpus/reference/report.json` (the `--reference` regrade) and writes:

- `docs/REFUSALS.json` — every refused document as one row
  `{corpus, font, path, input_kind, stage, code, detail?}`, one row per
  corpus per grading font, the same rows the report records (passes are
  counted, not listed);
- the table between the `<!-- refusal-summary:start -->` and
  `<!-- refusal-summary:end -->` markers in `docs/REFUSALS.md`: refusals
  per corpus and class.

    cargo run --release -p logifos-corpus -- --reference > corpus/reference/report.json
    python3 scripts/refusal-list.py

A report whose format version predates the refusal list, or whose rows
disagree with its refusal total, is an error. `--check` exits nonzero when
the two documents are not what the report generates.
"""
import argparse
import collections
import json
import pathlib
import sys

START = "<!-- refusal-summary:start -->"
END = "<!-- refusal-summary:end -->"
FIELDS = ("corpus", "font", "path", "input_kind", "stage", "code")


def refusal_rows(report: dict) -> list[dict]:
    if report.get("format_version") != 2:
        raise SystemExit(
            "report has no refusal list (format_version %r): regrade first"
            % report.get("format_version")
        )
    rows = report.get("refusals")
    if not isinstance(rows, list):
        raise SystemExit("report.refusals is not a list")
    for row in rows:
        for field in FIELDS:
            value = row.get(field)
            if field == "font" and value is None:
                continue
            if not isinstance(value, str) or not value:
                raise SystemExit("refusal row has no %s: %r" % (field, row))
        extra = set(row) - set(FIELDS) - {"detail"}
        if extra:
            raise SystemExit("refusal row has unknown fields %r" % sorted(extra))
    total = report.get("totals", {}).get("refusal")
    if total != len(rows):
        raise SystemExit(
            "report lists %d refusal rows but totals.refusal is %r" % (len(rows), total)
        )
    ordered = []
    for row in rows:
        keyed = {field: row.get(field) for field in FIELDS}
        if "detail" in row:
            keyed["detail"] = row["detail"]
        ordered.append(keyed)
    return ordered


def render_json(report: dict) -> str:
    rows = refusal_rows(report)
    lines = [
        "{",
        ' "format_version": 1,',
        ' "source": "corpus/reference/report.json",',
        ' "totals": %s,'
        % json.dumps(report["totals"], ensure_ascii=False, sort_keys=True),
        ' "refusals": [',
    ]
    for index, row in enumerate(rows):
        comma = "," if index + 1 < len(rows) else ""
        lines.append("  %s%s" % (json.dumps(row, ensure_ascii=False), comma))
    lines.append(" ]")
    lines.append("}")
    return "\n".join(lines) + "\n"


def render_summary(report: dict) -> str:
    rows = refusal_rows(report)
    per_corpus = collections.defaultdict(collections.Counter)
    for row in rows:
        per_corpus[row["corpus"]][row["code"]] += 1
    lines = [
        "| Corpus | Refusals | Classes |",
        "| --- | ---: | --- |",
    ]
    for corpus in sorted(per_corpus):
        classes = per_corpus[corpus]
        cells = " · ".join(
            "`%s` %s" % (code, f"{count:,}")
            for code, count in sorted(classes.items(), key=lambda item: (-item[1], item[0]))
        )
        lines.append("| %s | %s | %s |" % (corpus, f"{sum(classes.values()):,}", cells))
    lines.append(
        "| **total** | **%s** | |" % f"{sum(sum(c.values()) for c in per_corpus.values()):,}"
    )
    return "\n".join(lines)


def replace_summary(markdown: str, summary: str) -> str:
    start = markdown.find(START)
    end = markdown.find(END)
    if start < 0 or end < 0 or end < start:
        raise SystemExit("docs/REFUSALS.md has no refusal-summary markers")
    return markdown[: start + len(START)] + "\n" + summary + "\n" + markdown[end:]


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "--report",
        type=pathlib.Path,
        default=pathlib.Path("corpus/reference/report.json"),
    )
    parser.add_argument("--json-out", type=pathlib.Path, default=pathlib.Path("docs/REFUSALS.json"))
    parser.add_argument("--markdown", type=pathlib.Path, default=pathlib.Path("docs/REFUSALS.md"))
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    report = json.loads(args.report.read_text())
    listing = render_json(report)
    markdown = replace_summary(args.markdown.read_text(), render_summary(report))
    if args.check:
        stale = []
        if not args.json_out.is_file() or args.json_out.read_text() != listing:
            stale.append(str(args.json_out))
        if args.markdown.read_text() != markdown:
            stale.append(str(args.markdown))
        for path in stale:
            print(f"stale: {path}", file=sys.stderr)
        return 1 if stale else 0
    args.json_out.write_text(listing)
    args.markdown.write_text(markdown)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
