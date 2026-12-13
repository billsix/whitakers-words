"""List private module-level Rust functions called from exactly one place.

A worklist for the Rust standard's Locals rule 4 ("a helper with one caller
is nested inside that caller"). A function stays at module level when it is
`pub`/`pub(crate)`, has a doctest, or is called from a test; this lists only
private, non-test functions with one call site, each reviewed by hand.

Run from anywhere; writes data/one-caller-fns.txt next to this script.
"""

import pathlib
import re

ROOT: pathlib.Path = pathlib.Path(__file__).resolve().parents[3]
OUT: pathlib.Path = pathlib.Path(__file__).resolve().parent / "data" / "one-caller-fns.txt"
PRIVATE_FN: re.Pattern[str] = re.compile(r"^fn ([a-z_][a-z0-9_]*)\b")


def main() -> None:
    """Write `path:line: name -> caller line` for each one-caller function."""
    sources: list[pathlib.Path] = sorted(
        path for path in (ROOT / "rust").glob("words*/**/*.rs") if "target" not in path.parts
    )
    texts: dict[pathlib.Path, list[str]] = {path: path.read_text().splitlines() for path in sources}
    hits: list[str] = []
    for path, lines in texts.items():
        for i, line in enumerate(lines):
            m: re.Match[str] | None = PRIVATE_FN.match(line)
            if m is None or m.group(1) == "main":
                continue
            call: re.Pattern[str] = re.compile(rf"\b{m.group(1)}\b")
            sites: list[str] = [
                f"{other.relative_to(ROOT)}:{j + 1}"
                for other, other_lines in texts.items()
                for j, text in enumerate(other_lines)
                if j != i or other != path
                if call.search(text) and not text.lstrip().startswith(("//", "///"))
            ]
            if len(sites) == 1:
                hits.append(f"{path.relative_to(ROOT)}:{i + 1}: {m.group(1)} <- {sites[0]}")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("".join(f"{hit}\n" for hit in hits))
    print(f"{len(hits)} one-caller functions -> {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
