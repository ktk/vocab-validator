---
name: rvv
description: >-
  Validate the vocabulary usage of RDF data with `rvv`: checks every class and property IRI in
  N-Triples or Turtle against well-known vocabularies (schema.org, OWL, SKOS, FOAF, DCAT, PROV, …)
  and flags non-existent terms and `https://schema.org/`. Use this skill after generating or
  editing RDF (mappings, CONSTRUCT output, hand-written Turtle) and before loading or committing
  it, or when a typo'd term is suspected.
---

# Checking vocabulary usage with rvv

`rvv` catches terms that don't exist in a known vocabulary, e.g. `schema:naem` or
`schema:Organisation`, which RDF tools otherwise accept silently. Run it on every generated file.
Install: `cargo install zazuko-rvv` (the command is `rvv`).

```sh
rvv update-vocabs                 # once: builds the vocabulary cache from @zazuko/rdf-vocabularies
rvv validate output.nt            # .nt and .ttl are detected by extension
rvv validate -f turtle data.rdf   # -f ntriples | turtle when the extension says nothing
cat output.nt | rvv validate -    # stdin (default when no file is given)
```

## Reading the result

| Output | Meaning | Exit | Do |
|---|---|---|---|
| ❌ Invalid terms | Namespace known, term doesn't exist | 1 | Fix the term in the mapping or query (typo, wrong case, wrong class/property) |
| ⚠️ HTTPS schema.org | `https://schema.org/…` used | 0 | Use `http://schema.org/`: that's what schema.org data and tools expect |
| 💡 Unknown vocabularies | Namespace not in the cache | 0 | Expected for project-specific vocabularies; check it's intended and not a misspelt namespace |
| ✅ All vocabulary usages are valid | — | 0 | — |

- It checks **terms, not modelling**: a valid property on the wrong class, a wrong datatype or a
  broken IRI scheme pass. Necessary, not sufficient.
- If it warns that the cache is missing, run `rvv update-vocabs`; without the cache everything is
  "unknown" and typos go unnoticed.
- Malformed N-Triples lines are skipped with a warning, not fatal: **read the warnings**.

## Pitfalls

- **N-Quads are not supported**: every quad line is skipped as malformed and the result is
  still "✅ All valid" with exit 0. Validate the triples instead, e.g. convert with sop:
  `sop parse data.nq ! merge --drop ! serialize -f nt | rvv validate -f ntriples -`
- **Compressed files**: `rvv validate data.nt.gz` fails ("not valid UTF-8") but exits 0. Decompress
  first (`gzip -dc data.nt.gz | rvv validate -f ntriples -`) or use the sop pipe above, which reads
  `.gz` directly.
- In scripts, treat skipped lines as failures: the warnings go to **stderr** (`Warning: skipping
  invalid line`), the result to stdout, e.g. `rvv validate f.nt 2>err.txt && ! grep -q skipping err.txt`.
