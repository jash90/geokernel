#!/usr/bin/env python3
"""Check the replay gap families and the phase-2 register against their ledgers."""

import argparse
import csv
import re
import sys
import tomllib
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIFFERENCES = "DIFFERENCES.md"
REGISTER = "docs/phase-2-register.md"
GOLDEN = "crates/geo-golden/known-gaps.toml"
TPAIRS = "crates/geo-golden/t-pairs-gaps.toml"
TABLES = {
    "Golden corpus gap families": GOLDEN,
    "Verified t-pairs gap families": TPAIRS,
    "Import gap families": "crates/geo-import/known-import-gaps.toml",
}
OVERLAYS = ("crates/geo-golden/known-gaps-giac.toml", "crates/geo-golden/t-pairs-gaps-giac.toml")
MATRICES = {
    "command-matrix": (("command",), "status", "notes"),
    "script-commands": (("command", "form"), "repo_status", "evidence"),
    "mode-matrix": (("mode", "id"), "repo_status", "gaps"),
    "options-matrix": (("option",), "repo_status", "evidence"),
    "property-matrix": (("property", "kind"), "repo_status", "evidence"),
    "animation-matrix": (("behaviour",), "repo_status", "gaps"),
    "kinds": (("kind",), None, "notes"),
}
STEPS = {
    "1": "Further probability",
    "2": "Further statistics, charts and spreadsheet analysis",
    "3": "Probability calculator",
    "4": "CAS and the CAS toolbar",
    "5": "3D, OFF, 3D animation and scripts",
    "6": "Exports other than GIF and printing",
    "7": "Languages",
    "8": "JavaScript",
    "9": "Online and Notes",
    "sound": "Sound",
}
PHASE_PREFIX = re.compile(r"^Phase 2 \((?:step ([1-9])|(sound))\):\s+\S")
PHASE_LIKE = re.compile(r"^phase[ -]*2\b|\bphase[ -]*2\s*\(\s*(?:step|sound)\b", re.I)


def phase_step(reason, where):
    match = PHASE_PREFIX.match(reason)
    if match:
        if PHASE_LIKE.search(reason[match.end() - 1:]):
            raise ValueError(f"{where}: repeated phase-2 marker")
        return match[1] or match[2]
    if PHASE_LIKE.search(reason):
        raise ValueError(f"{where}: malformed or misplaced phase-2 marker")
    return None


def markdown_rows(path):
    lines = (ROOT / path).read_text(encoding="utf-8").splitlines()
    section = ""
    for index, line in enumerate(lines):
        if line.startswith("## "):
            section = line[3:]
        if not line.startswith("| ") or line.startswith("| ---"):
            continue
        if index + 1 < len(lines) and lines[index + 1].startswith("| ---"):
            continue  # Table header.
        cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line)[1:-1]]
        yield section, index + 1, cells


def toml_rows(path):
    source = (ROOT / path).read_text(encoding="utf-8")
    ledger = tomllib.loads(source)
    for key in ("gap", "reclassified", "saved_tangency"):
        entries = ledger.get(key, [])
        lines = [
            line_no for line_no, line in enumerate(source.splitlines(), 1)
            if re.match(rf"\s*\[\[\s*{key}\s*\]\]", line)
        ]
        for line_no, entry in zip(lines, entries, strict=True):
            ident = entry["id"] + ("@" + entry["label"] if "label" in entry else "")
            step = entry.get("phase_step")
            if "phase" in entry or "phase_step" in entry:
                phase = entry.get("phase")
                if type(phase) is not int or phase != 2 or not isinstance(step, str) or step not in STEPS:
                    raise ValueError(f"{path}:{line_no}: {ident}: expected phase = 2 and a valid phase_step")
                if entry.get("agrees"):
                    raise ValueError(f"{path}:{line_no}: {ident}: an agreement cannot be a phase-2 gap")
            if not entry.get("agrees"):
                yield ident, line_no, step


def matrix_rows(path, id_columns, status_column, note_column):
    with (ROOT / path).open(encoding="utf-8", newline="") as source:
        reader = csv.DictReader(source)
        header = reader.fieldnames
        line_no = reader.line_num + 1
        for row in reader:
            ident = " / ".join(row[key] for key in id_columns)
            step = phase_step(row[note_column], f"{path}:{line_no}: {ident}")
            if status_column:
                statuses = {row[status_column]}
            else:
                statuses = {row[key] for key in header if key not in (*id_columns, note_column)}
            if step and "out_of_scope" not in statuses:
                raise ValueError(f"{path}:{line_no}: {ident}: phase-2 entries need out_of_scope status")
            if step and statuses & {"partial", "todo", "no"}:
                raise ValueError(f"{path}:{line_no}: {ident}: phase-2 entry also has an open status")
            is_open = bool(statuses & {"partial", "todo", "no"})
            yield ident, line_no, step, is_open
            line_no = reader.line_num + 1


def collect_register():
    counts = {}
    deferred = {step: [] for step in STEPS}

    def record(label, path, ident, line_no, step, is_open):
        counts.setdefault(label, Counter())
        if step:
            counts[label]["deferred"] += 1
            deferred[step].append((label, path, ident, line_no))
        elif is_open:
            counts[label]["open"] += 1

    found = {title: Counter() for title in TABLES}
    for section, line_no, cells in markdown_rows(DIFFERENCES):
        heading, *_, reason = cells
        if any(phase_step(cell, f"{DIFFERENCES}:{line_no}") for cell in cells[:-1]):
            raise ValueError(f"{DIFFERENCES}:{line_no}: phase-2 marker belongs in the reason")
        step = phase_step(reason, f"{DIFFERENCES}:{line_no}")
        if section in TABLES:
            ids = re.findall(r"`([^`]+)`", heading) if heading.startswith("`") and reason else []
            found[section].update((ident, step) for ident in ids)
            if step and not ids:
                raise ValueError(f"{DIFFERENCES}:{line_no}: phase-2 family needs exact IDs")
            if ids:
                ident = ids[0] if len(ids) == 1 else f"{ids[0]} (+{len(ids) - 1})"
                record(f"{DIFFERENCES} ({section})", DIFFERENCES, ident, line_no, step, True)
        else:
            is_open = not any("Forced:" in cell for cell in cells[1:])
            record(f"{DIFFERENCES} (prose)", DIFFERENCES, heading, line_no, step, is_open)

    for name, (id_columns, status_column, note_column) in MATRICES.items():
        path = f"docs/{name}.csv"
        for ident, line_no, step, is_open in matrix_rows(path, id_columns, status_column, note_column):
            record(path, path, ident, line_no, step, is_open)

    errors = []
    for section, path in TABLES.items():
        counts.setdefault(f"{DIFFERENCES} ({section})", Counter())
        entries = list(toml_rows(path))
        expected = Counter((ident, step) for ident, _, step in entries)
        for label, remainder in (
            ("undocumented or with the wrong phase", expected - found[section]),
            ("stale, repeated or with the wrong phase", found[section] - expected),
        ):
            if remainder:
                ids = ", ".join(sorted(f"{ident} [{step or 'unmarked'}]" for ident, step in remainder))
                errors.append(f"{section}: {label}: {ids}")
        if expected == found[section]:
            print(f"{section}: {len(entries)} entries documented")
        counts.setdefault(path, Counter())
        for ident, line_no, step in entries:
            record(path, path, ident, line_no, step, True)
    for path in OVERLAYS:
        counts.setdefault(path, Counter())
        for ident, line_no, step in toml_rows(path):
            record(path, path, ident, line_no, step, True)

    if errors:
        raise ValueError("\n".join(errors))
    return counts, deferred


def register_markdown(counts, deferred):
    lines = [
        "# Phase 2 register",
        "",
        "Steps follow section 7 of the focused desktop-parity plan.",
        "Sound follows section 3.3 item 3.",
        "A marker records a gap whose remaining work depends on a deferred feature.",
        "Recorded mismatches still take part in golden and t-pairs replay.",
        "Markdown reasons and matrix notes use the numbered step or sound prefix.",
        "Replay ledgers use `phase = 2` and a string `phase_step`.",
        "",
        "Counts are per ledger. The differences tables count Markdown rows, including one row",
        "per family. For the prose tables, the open count uses unmarked rows without",
        "`Forced:`. Matrices count open status rows and explicitly deferred rows.",
        "The TOML counts include every recorded mismatch. Giac overlays count their own",
        "mismatches and omit agreement entries.",
        "",
        "Regenerate this file with `python3 -I tools/check_gap_documentation.py --write-register`.",
        "",
        "| Ledger | Phase 1 open | Phase 2 deferred |",
        "| --- | ---: | ---: |",
    ]
    for label, count in counts.items():
        lines.append(f"| {label} | {count['open']} | {count['deferred']} |")

    for step, title in STEPS.items():
        heading = title if step == "sound" else f"Step {step}. {title}"
        lines.extend(("", f"## {heading}", "", "| Ledger | Entry |", "| --- | --- |"))
        for label, path, ident, line_no in deferred[step]:
            relative = path.removeprefix("docs/") if path.startswith("docs/") else f"../{path}"
            raw = "?plain=1" if path == DIFFERENCES else ""
            link = f"{relative}{raw}#L{line_no}"
            ident = ident.replace("[", r"\[").replace("]", r"\]")
            lines.append(f"| {label} | [{ident}]({link}) |")
        if not deferred[step]:
            lines.append("| — | — |")
    return "\n".join((*lines, ""))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write-register", action="store_true", help=f"regenerate {REGISTER}")
    args = parser.parse_args()
    try:
        text = register_markdown(*collect_register())
        path = ROOT / REGISTER
        if args.write_register:
            path.write_text(text, encoding="utf-8")
        elif not path.exists() or path.read_text(encoding="utf-8") != text:
            raise ValueError(f"{REGISTER} is out of date; rerun with --write-register")
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1
    print(f"{REGISTER}: matches the phase-2 markers")
    return 0


if __name__ == "__main__":
    sys.exit(main())
