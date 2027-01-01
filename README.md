# rvv — RDF Vocabulary Validator

A fast CLI tool that validates RDF files against standard ontologies. It checks every class and property IRI used in a file against a local cache of well-known vocabularies (schema.org, FOAF, RDF, RDFS, OWL, and [80+ more](https://github.com/zazuko/rdf-vocabularies)).

## Install

### Cargo

```bash
cargo install zazuko-rvv
```

The crate is called `zazuko-rvv`; the installed command is `rvv`.

### Homebrew

```bash
brew tap ktk/tap
brew install rvv
```

### Build from source

Requires Rust 2024 edition (rustup recommended).

```bash
git clone https://github.com/ktk/vocab-validator
cd vocab-validator
cargo build --release
# binary at: target/release/rvv
```

After installing, fetch the vocabulary cache:

```bash
rvv update-vocabs
```

## Usage

```bash
rvv validate data.ttl                  # one file
rvv validate out/*.nt out/*.nq.gz      # several files, results per file
cat data.nt | rvv validate             # stdin (or '-')
rvv validate --json data.nq            # machine-readable result
rvv validate --strict data.ttl         # https://schema.org/ terms count as errors
```

Formats: N-Triples (`.nt`), N-Quads (`.nq`), Turtle (`.ttl`), TriG (`.trig`), detected from the file
extension; `-f/--format ntriples|nquads|turtle|trig` sets it for all inputs. Without a recognisable
extension (stdin, `.rdf`, …) the input is read as N-Quads line by line, which also reads N-Triples.
Gzip-compressed input is detected by its content (`data.nq.gz`, or piped through stdin).

### Output

Per file, results are grouped into three categories, followed by the number of triples checked:

```
❌ Invalid terms (1):
  - http://schema.org/naem (property)

⚠️  HTTPS schema.org URLs (1) — use http:// instead:
  - https://schema.org/Person

💡 Unknown vocabularies (1) — not in cache:
  - http://example.org/custom/MyClass
(3 triples checked)
```

- **Invalid**: the namespace is known but the term doesn't exist.
- **HTTPS schema.org**: `https://schema.org/` instead of `http://schema.org/` (an error with `--strict`).
- **Unknown**: the namespace isn't in the vocabulary cache; expected for project vocabularies.

If everything is valid: `✅ All vocabulary usages are valid (N triples checked).` An input with no
triples at all is pointed out, since it usually means an empty or wrongly generated file.

N-Triples and N-Quads are parsed line by line: a malformed line is skipped and reported as
`file:line: skipped line: …` on stderr, and the rest of the file is still checked. A Turtle or TriG
syntax error stops parsing of that file (`file: error: …`). Either way the result is incomplete, and
the exit code says so.

`--json` prints, per file: path, format, gzip, triples checked, invalid terms (with kind), https
terms, unknown terms, skipped lines (line number and message) and a fatal error, plus the overall
`valid` and `exit_code`.

### Exit codes

| Code | Meaning |
|------|---------|
| `0` | Every input read completely; no invalid terms (https and unknown vocabularies are only warnings) |
| `1` | Invalid terms found (with `--strict` also https://schema.org/ terms) |
| `2` | An input could not be read or parsed completely: missing file, syntax error, skipped lines. Takes precedence over `1` |

## Vocabulary cache

The cache is built from the [`@zazuko/rdf-vocabularies`](https://github.com/zazuko/rdf-vocabularies) NPM package and stored in the platform cache directory (`~/Library/Caches/rvv/` on macOS, `~/.cache/rvv/` on Linux).

Refresh it any time to pick up new vocabulary versions:

```bash
rvv update-vocabs
```

## Samples

```bash
rvv validate samples/valid.ttl        # ✅ all valid
rvv validate samples/invalid.ttl      # ❌ invalid terms
rvv validate samples/https_schema.ttl # ⚠️  https warnings
rvv validate samples/unknown.ttl      # 💡 unknown vocabularies
rvv validate samples/error_recovery.nt # line-by-line error recovery (exit 2)
```

## Built with

- [sophia](https://github.com/pchampin/sophia_rs) — RDF parsing
- [@zazuko/rdf-vocabularies](https://github.com/zazuko/rdf-vocabularies) — ontology data
- [clap](https://github.com/clap-rs/clap) — CLI parsing

## Agent skill

`skill/rvv/SKILL.md` is an agent skill (`SKILL.md` format) that teaches coding agents when and how to run `rvv` and how to read its result. Copy or symlink the `skill/rvv` directory into your agent's skills directory (for Claude Code: `~/.claude/skills/rvv`).
