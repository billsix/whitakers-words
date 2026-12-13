# Study Whitaker's WORDS and choose a language for porting the Ada

**Created:** 2026-10-24 (William Emerison Six <billsix@gmail.com>). **Done:**
2026-10-27; archived 2026-12-13.

The maintainer asked for a study of the Ada program, reference notes, and a feasibility
recommendation for porting it to Rust (preferred), Python or Go, with the goal of
removing the Ada and keeping one engine that C, C++, native and web programs can use.

The study mapped the Ada's layered library structure, found that the binary
`*.GEN`/`*.SEC` files are a cache regenerated from the shipped text data (so a port can
parse the text and skip them), compared the three languages on that goal, and listed
prior art. It recommended Rust, built library-first with a C ABI, byte-identical to the
Ada on the `test/` fixtures, parsing the text data. The maintainer accepted that on
2026-10-27, and the port became `tasks/port-ada-to-rust-core-library-and-cli.md`. The
separate reference documents this task planned were folded into that port task instead.

The findings and the reasoning for the choice are in
`tasks/reference/ada-architecture-and-port-rationale.md`.
