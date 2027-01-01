---
name: rvv
description: >-
  Validate the vocabulary usage of RDF data with `rvv`: checks every class and property IRI in
  N-Triples, N-Quads, Turtle or TriG files (also gzipped) against well-known vocabularies (schema.org, OWL, SKOS, FOAF, DCAT, PROV, …)
  and flags non-existent terms and `https://schema.org/`. Use this skill after generating or
  editing RDF (mappings, CONSTRUCT output, hand-written Turtle) and before loading or committing
  it, or when a typo'd term is suspected.
---

# Checking vocabulary usage with rvv

`rvv` catches terms that don't exist in a known vocabulary, e.g. `schema:naem` or
`schema:Organisation`, which RDF tools otherwise accept silently. Run it on every generated file.
Install: `cargo install zazuko-rvv` (the command is `rvv`).

```sh
rvv update-vocabs                  # once: builds the vocabulary cache from @zazuko/rdf-vocabularies
rvv validate output/data.nt        # .nt .nq .ttl .trig detected by extension; .gz by content
rvv validate out/*.nt out/*.nq.gz  # several files in one call, results per file
rvv validate --json out/*.nt       # machine-readable: parse this instead of the text
rvv validate --strict data.ttl     # https://schema.org/ terms count as errors
cat data.nt | rvv validate         # stdin; -f ntriples|nquads|turtle|trig to set the format
```

Needs rvv 0.2 or later (`rvv --version`). Older versions silently pass N-Quads and gzip input:
validate the `.nt` there, or pipe through `sop parse f.nq ! merge --drop ! serialize -f nt`.

## Exit codes: decide on these, not on the text

| Exit | Meaning | Do |
|---|---|---|
| 0 | All inputs read completely, no invalid terms | Check the "triples checked" count is plausible (0 means an empty input) |
| 1 | Invalid terms (with `--strict` also https schema.org) | Fix the terms (see below) |
| 2 | Input problem: missing file, syntax error, skipped lines. Takes precedence over 1 | Fix the file first: the vocabulary result is incomplete |

Problems are printed as `file:line: skipped line: …` / `file: error: …` on stderr. `--json` gives
per file: `triples`, `invalid` (`iri`, `kind`), `https_schema_org`, `unknown`, `skipped` (`line`,
`message`), `error`; overall `valid` and `exit_code`.

## Reading the result

| Output | Meaning | Exit | Do |
|---|---|---|---|
| ❌ Invalid terms | Namespace known, term doesn't exist | 1 | Fix the term in the mapping or query (typo, wrong case, wrong class/property) |
| ⚠️ HTTPS schema.org | `https://schema.org/…` used | 0 | Use `http://schema.org/`: that's what schema.org data and tools expect |
| 💡 Unknown vocabularies | Namespace not in the cache | 0 | Expected for project-specific vocabularies; check it's intended and not a misspelt namespace |
| ✅ All vocabulary usages are valid (N triples checked) | — | 0 | — |

- It checks **terms, not modelling**: a valid property on the wrong class, a wrong datatype or a
  broken IRI scheme pass. Necessary, not sufficient.
- If it warns that the cache is missing, run `rvv update-vocabs`; without the cache everything is
  "unknown" and typos go unnoticed.

## Pitfalls

- Validate what gets loaded: the final file (after any conversion to N-Quads), not an
  intermediate one.
- Project vocabularies show up as "unknown" on every run; a namespace that should be known but is
  listed as unknown is usually misspelt (`http://schema.org` without the slash, a typo in the host).
