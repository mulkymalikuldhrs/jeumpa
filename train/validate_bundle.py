#!/usr/bin/env python3
"""Validate a Jeumpa model bundle against the v1 contract schema.

Contract: docs/model-artifact.md, ADR-0004. The schema marks every object
with `additionalProperties: false`, so an unknown field is an error and
not something to ignore. The contract only holds if producers actually
run this check:

- `train/export_onnx.py` validates before reading a bundle;
- `scripts/parity.sh` validates both bundles before and after export;
- `--self-test` proves the validator rejects unknown fields, a wrong
  type, and a broken nested object instead of silently accepting them.

Usage:

    python train/validate_bundle.py                 # both recorded bundles
    python train/validate_bundle.py runs/002-wdbc-baseline
    python train/validate_bundle.py runs/005-wdbc-mlp/model.json
    python train/validate_bundle.py --self-test
"""

from __future__ import annotations

import copy
import json
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMA_PATH = ROOT / "schemas" / "model-bundle.schema.json"
DEFAULT_BUNDLES = (
    ROOT / "runs" / "002-wdbc-baseline",
    ROOT / "runs" / "005-wdbc-mlp",
)


def load_schema() -> dict:
    return json.loads(SCHEMA_PATH.read_text())


def validator():
    try:
        from jsonschema import Draft202012Validator, FormatChecker
    except ImportError as error:  # pragma: no cover - environment problem
        raise SystemExit(
            "validate_bundle: jsonschema is required; "
            "install train/requirements.txt"
        ) from error
    return Draft202012Validator(load_schema(), format_checker=FormatChecker())


def validate_document(document: dict) -> list[str]:
    """Returns sorted `path: message` failures; an empty list means valid."""
    failures = []
    for error in validator().iter_errors(document):
        location = "/".join(str(part) for part in error.absolute_path) or "<root>"
        failures.append(f"{location}: {error.message}")
    return sorted(failures)


def resolve(path: pathlib.Path) -> pathlib.Path:
    return path / "model.json" if path.is_dir() else path


def validate_path(path: pathlib.Path) -> list[str]:
    target = resolve(path)
    if not target.is_file():
        return [f"{target}: file not found"]
    try:
        document = json.loads(target.read_text())
    except json.JSONDecodeError as error:
        return [f"{target}: invalid JSON ({error})"]
    return [f"{target}: {failure}" for failure in validate_document(document)]


def self_test() -> int:
    baseline = DEFAULT_BUNDLES[0] / "model.json"
    document = json.loads(baseline.read_text())
    if validate_document(document):
        print(f"contract self-test: {baseline} does not validate", file=sys.stderr)
        return 1

    mutations = [
        ("unknown root field", lambda bundle: bundle.update({"unexpected": 1})),
        (
            "unknown nested field",
            lambda bundle: bundle["model"].update({"unexpected": 1}),
        ),
        ("wrong scalar type", lambda bundle: bundle["model"].update({"params": "62"})),
        ("missing required field", lambda bundle: bundle.pop("limits")),
    ]
    with tempfile.TemporaryDirectory() as directory:
        scratch = pathlib.Path(directory) / "model.json"
        for label, mutate in mutations:
            candidate = copy.deepcopy(document)
            mutate(candidate)
            scratch.write_text(json.dumps(candidate))
            failures = validate_path(scratch)
            if not failures:
                print(
                    f"contract self-test: {label} was accepted, not rejected",
                    file=sys.stderr,
                )
                return 1

    print(
        "contract self-test: passed "
        f"({len(mutations)} bad bundles rejected, recorded bundle accepted)"
    )
    return 0


def main(argv: list[str]) -> int:
    arguments = argv[1:]
    if arguments and arguments[0] == "--self-test":
        return self_test()

    targets = [pathlib.Path(argument) for argument in arguments] or list(DEFAULT_BUNDLES)
    failed = False
    for target in targets:
        failures = validate_path(target)
        if failures:
            failed = True
            for failure in failures:
                print(f"contract: {failure}", file=sys.stderr)
        else:
            print(f"contract: {resolve(target)} OK")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
