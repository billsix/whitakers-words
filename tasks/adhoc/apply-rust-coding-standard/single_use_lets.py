"""List Rust `let` bindings whose name is used only once afterwards.

A heuristic worklist for the Rust standard's Locals rule 1 ("a `let` bound
once and used once is inlined"); no lint reports it. A binding's scope is
approximated as the lines after it until the indentation drops below the
`let`'s own. Every hit is reviewed by hand before anything is inlined.

Run from anywhere; it reads rust/ and writes data/single-use-lets.txt next to
this script.
"""

import pathlib
import re

ROOT: pathlib.Path = pathlib.Path(__file__).resolve().parents[3]
OUT: pathlib.Path = pathlib.Path(__file__).resolve().parent / "data" / "single-use-lets.txt"
LET: re.Pattern[str] = re.compile(r"^(\s*)let (?:mut )?([a-z_][a-z0-9_]*)\s*[:=]")


def indent_of(line: str) -> int:
    """Return the number of leading spaces of a non-blank line.

    Args:
        line: One source line.

    Returns:
        The indentation width.
    """
    return len(line) - len(line.lstrip(" "))


def uses_after(lines: list[str], start: int, name: str, indent: int) -> int:
    """Count uses of `name` in the scope that follows line `start`.

    Args:
        lines: The file's lines.
        start: Index of the `let` line.
        name: The bound name.
        indent: The `let` line's indentation.

    Returns:
        How many times the name occurs before the scope ends.
    """
    word: re.Pattern[str] = re.compile(rf"\b{re.escape(name)}\b")
    # The rest of the `let` statement, after the name itself.
    first: str = lines[start].split(name, 1)[1]
    count: int = len(word.findall(first.split("=", 1)[1])) if "=" in first else 0
    for line in lines[start + 1 :]:
        if line.strip() and indent_of(line) < indent:
            break
        if LET.match(line) and LET.match(line).group(2) == name:
            count += len(word.findall(line.split("=", 1)[1])) if "=" in line else 0
            break
        count += len(word.findall(line))
    return count


def main() -> None:
    """Write `path:line: name` for every single-use binding found."""
    hits: list[str] = []
    sources: list[pathlib.Path] = sorted((ROOT / "rust").glob("words*/**/*.rs"))
    for path in sources:
        if "target" in path.parts:
            continue
        lines: list[str] = path.read_text().splitlines()
        for i, line in enumerate(lines):
            m: re.Match[str] | None = LET.match(line)
            if m is None or m.group(2).startswith("_"):
                continue
            if uses_after(lines, i, m.group(2), len(m.group(1))) == 1:
                hits.append(f"{path.relative_to(ROOT)}:{i + 1}: {m.group(2)}")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("".join(f"{hit}\n" for hit in hits))
    print(f"{len(hits)} single-use bindings -> {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
