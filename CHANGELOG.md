# Changelog

## 0.2.0

Made for scripts and coding agents: rvv no longer reports data it did not check as valid.

- **N-Quads and TriG are validated.** Before, every N-Quads line was skipped as malformed and the
  result was still "all valid" with exit 0.
- **Gzip input** is detected by its content (`*.nq.gz`, or through stdin) and decompressed.
- **Exit code 2 for input problems**: unreadable file, Turtle/TriG syntax error, or skipped
  N-Triples/N-Quads lines. Before, these exited 0. Exit code 1 (invalid terms) is unchanged; 2 takes
  precedence.
- **Several input files** in one call, with results per file.
- **`--json`** output: per file triples checked, invalid terms with kind, https and unknown terms,
  skipped lines with line numbers, fatal errors; overall `valid` and `exit_code`.
- **`--strict`**: https://schema.org/ terms are errors (exit 1).
- Messages in `file:line: …` form on stderr; every result states how many triples were checked,
  and an input without triples is pointed out.
- `-f/--format` accepts `ntriples`, `nquads`, `turtle`, `trig` (and `nt`, `nq`, `ttl`); unknown
  values are rejected. Without a recognisable extension, input is read as N-Quads line by line.
- Agent skill in `skill/rvv/SKILL.md`; it replaces `docs/llm-instructions.md`.

## 0.1.1

- Published on crates.io as `zazuko-rvv`.
