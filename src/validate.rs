use crate::vocab::{IriStatus, VocabCache, load_vocabs};
use flate2::read::MultiGzDecoder;
use serde::Serialize;
use sophia::api::prelude::{Quad, QuadSource, Term, Triple, TripleSource};
use sophia::turtle::parser::{nq, trig, turtle};
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
/// Skipped lines printed per file in text output; all of them are in the JSON output.
const MAX_PRINTED_ERRORS: usize = 20;

/// Exit code: every input was read and every term is valid.
pub const EXIT_OK: i32 = 0;
/// Exit code: invalid terms (or, with `--strict`, https://schema.org/ terms).
pub const EXIT_INVALID: i32 = 1;
/// Exit code: an input could not be read or parsed completely (takes precedence over 1).
pub const EXIT_INPUT: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    NTriples,
    NQuads,
    Turtle,
    TriG,
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "ntriples" | "nt" | "n-triples" => Some(Self::NTriples),
            "nquads" | "nq" | "n-quads" => Some(Self::NQuads),
            "turtle" | "ttl" => Some(Self::Turtle),
            "trig" => Some(Self::TriG),
            _ => None,
        }
    }

    /// Detect from a file name, ignoring a trailing `.gz`.
    fn from_path(path: &str) -> Option<Self> {
        let name = path.strip_suffix(".gz").unwrap_or(path);
        let ext = name.rsplit_once('.').map(|(_, e)| e)?;
        Self::parse(ext)
    }
}

#[derive(Debug, Serialize)]
pub struct LineError {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct InvalidTerm {
    pub iri: String,
    pub kind: &'static str,
}

#[derive(Debug, Serialize)]
pub struct FileReport {
    pub path: String,
    pub format: Option<Format>,
    pub gzip: bool,
    /// Triples (or quads) whose terms were checked.
    pub triples: usize,
    pub invalid: Vec<InvalidTerm>,
    pub https_schema_org: Vec<String>,
    pub unknown: Vec<String>,
    /// Lines of N-Triples/N-Quads that could not be parsed and were skipped.
    pub skipped: Vec<LineError>,
    /// Fatal problem: unreadable input or a Turtle/TriG syntax error (parsing stopped there).
    pub error: Option<String>,
}

impl FileReport {
    fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            format: None,
            gzip: false,
            triples: 0,
            invalid: vec![],
            https_schema_org: vec![],
            unknown: vec![],
            skipped: vec![],
            error: None,
        }
    }

    fn input_problem(&self) -> bool {
        self.error.is_some() || !self.skipped.is_empty()
    }
}

#[derive(Default)]
struct Findings {
    invalid: BTreeSet<(String, &'static str)>,
    https: BTreeSet<String>,
    unknown: BTreeSet<String>,
    triples: usize,
}

impl Findings {
    /// Checks the predicate, and for rdf:type the object as a class.
    fn check(&mut self, p: &str, o: Option<&str>, vocabs: &VocabCache) {
        self.triples += 1;
        if p == RDF_TYPE {
            if let Some(obj) = o {
                match vocabs.check_class(obj) {
                    IriStatus::Valid => {}
                    IriStatus::HttpsSchemaOrg => {
                        self.https.insert(obj.to_string());
                    }
                    IriStatus::Invalid => {
                        self.invalid.insert((obj.to_string(), "class"));
                    }
                    IriStatus::Unknown => {
                        self.unknown.insert(obj.to_string());
                    }
                }
            }
        } else {
            match vocabs.check_property(p) {
                IriStatus::Valid => {}
                IriStatus::HttpsSchemaOrg => {
                    self.https.insert(p.to_string());
                }
                IriStatus::Invalid => {
                    self.invalid.insert((p.to_string(), "property"));
                }
                IriStatus::Unknown => {
                    self.unknown.insert(p.to_string());
                }
            }
        }
    }

    fn check_terms<T: Term>(&mut self, p: T, o: T, vocabs: &VocabCache) {
        if let Some(p_iri) = p.iri() {
            let o_iri = o.iri();
            self.check(p_iri.as_str(), o_iri.as_ref().map(|i| i.as_str()), vocabs);
        }
    }
}

pub struct Options {
    pub format: Option<Format>,
    pub json: bool,
    pub strict: bool,
}

/// Validate all inputs, print the result and return the exit code.
pub fn run_validation(inputs: &[String], opts: &Options) -> anyhow::Result<i32> {
    let vocabs = load_vocabs()?;
    let reports: Vec<FileReport> = inputs
        .iter()
        .map(|input| validate_one(input, opts.format, &vocabs))
        .collect();

    let input_problem = reports.iter().any(FileReport::input_problem);
    let invalid = reports
        .iter()
        .any(|r| !r.invalid.is_empty() || (opts.strict && !r.https_schema_org.is_empty()));
    let code = if input_problem {
        EXIT_INPUT
    } else if invalid {
        EXIT_INVALID
    } else {
        EXIT_OK
    };

    if opts.json {
        #[derive(Serialize)]
        struct Out<'a> {
            valid: bool,
            exit_code: i32,
            files: &'a [FileReport],
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&Out {
                valid: code == EXIT_OK,
                exit_code: code,
                files: &reports
            })?
        );
    } else {
        print_text(&reports, opts.strict);
    }
    Ok(code)
}

/// Open an input (file or `-`), transparently decompressing gzip (detected by its magic bytes).
fn open(input: &str) -> io::Result<(Box<dyn BufRead>, bool)> {
    let raw: Box<dyn Read> = if input == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(input)?)
    };
    let mut reader = BufReader::new(raw);
    let gzip = reader.fill_buf()?.starts_with(&[0x1f, 0x8b]);
    if gzip {
        Ok((Box::new(BufReader::new(MultiGzDecoder::new(reader))), true))
    } else {
        Ok((Box::new(reader), false))
    }
}

fn validate_one(input: &str, format: Option<Format>, vocabs: &VocabCache) -> FileReport {
    let mut report = FileReport::new(input);
    let (reader, gzip) = match open(input) {
        Ok(r) => r,
        Err(e) => {
            report.error = Some(format!("cannot read input: {e}"));
            return report;
        }
    };
    report.gzip = gzip;

    // Without a recognisable extension (stdin, .rdf, …) the input is read line by line as
    // N-Quads, which also accepts N-Triples.
    let fmt = format
        .or_else(|| Format::from_path(input))
        .unwrap_or(Format::NQuads);
    report.format = Some(fmt);

    let mut f = Findings::default();
    match fmt {
        Format::NTriples | Format::NQuads => parse_lines(reader, vocabs, &mut f, &mut report),
        Format::Turtle => {
            let res = turtle::parse_bufread(reader)
                .for_each_triple(|t| f.check_terms(t.p(), t.o(), vocabs));
            if let Err(e) = res {
                report.error = Some(format!("Turtle syntax error: {e}"));
            }
        }
        Format::TriG => {
            let res = trig::parse_bufread(reader)
                .for_each_quad(|q| f.check_terms(q.p(), q.o(), vocabs));
            if let Err(e) = res {
                report.error = Some(format!("TriG syntax error: {e}"));
            }
        }
    }

    report.triples = f.triples;
    report.invalid = f
        .invalid
        .into_iter()
        .map(|(iri, kind)| InvalidTerm { iri, kind })
        .collect();
    report.https_schema_org = f.https.into_iter().collect();
    report.unknown = f.unknown.into_iter().collect();
    report
}

/// N-Triples / N-Quads line by line: a malformed line is recorded and skipped, the rest is checked.
fn parse_lines(
    reader: Box<dyn BufRead>,
    vocabs: &VocabCache,
    f: &mut Findings,
    report: &mut FileReport,
) {
    for (idx, line) in reader.lines().enumerate() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                report.error = Some(format!("cannot read line {}: {e}", idx + 1));
                return;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let res = nq::parse_str(trimmed).for_each_quad(|q| f.check_terms(q.p(), q.o(), vocabs));
        if let Err(e) = res {
            // The parser sees one line at a time: drop its "on line 1", the real line is ours.
            let message = e.to_string().replace(" on line 1 at position", " at position");
            report.skipped.push(LineError {
                line: idx + 1,
                message,
            });
        }
    }
}

fn print_list(items: impl IntoIterator<Item = String>) {
    for item in items {
        println!("  - {item}");
    }
}

fn print_text(reports: &[FileReport], strict: bool) {
    let several = reports.len() > 1;
    for r in reports {
        if several {
            println!("== {}", r.path);
        }
        if let Some(e) = &r.error {
            eprintln!("{}: error: {e}", r.path);
        }
        for s in r.skipped.iter().take(MAX_PRINTED_ERRORS) {
            eprintln!("{}:{}: skipped line: {}", r.path, s.line, s.message);
        }
        if r.skipped.len() > MAX_PRINTED_ERRORS {
            eprintln!(
                "{}: … {} more skipped lines (all of them with --json)",
                r.path,
                r.skipped.len() - MAX_PRINTED_ERRORS
            );
        }

        if !r.invalid.is_empty() {
            println!("❌ Invalid terms ({}):", r.invalid.len());
            print_list(r.invalid.iter().map(|t| format!("{} ({})", t.iri, t.kind)));
        }
        if !r.https_schema_org.is_empty() {
            let mark = if strict { "❌" } else { "⚠️ " };
            println!(
                "{mark} HTTPS schema.org URLs ({}) — use http:// instead:",
                r.https_schema_org.len()
            );
            print_list(r.https_schema_org.iter().cloned());
        }
        if !r.unknown.is_empty() {
            println!("💡 Unknown vocabularies ({}) — not in cache:", r.unknown.len());
            print_list(r.unknown.iter().cloned());
        }

        let checked = format!("{} triples checked", r.triples);
        if r.input_problem() {
            let skipped = if r.skipped.is_empty() {
                String::new()
            } else {
                let n = r.skipped.len();
                format!(", {n} line{} skipped", if n == 1 { "" } else { "s" })
            };
            let stopped = if r.error.is_some() {
                ", input not read completely"
            } else {
                ""
            };
            println!("⛔ Input problems ({checked}{skipped}{stopped}): the result is incomplete.");
        } else if r.invalid.is_empty() && r.https_schema_org.is_empty() && r.unknown.is_empty() {
            if r.triples == 0 {
                println!("✅ No vocabulary problems, but 0 triples checked: is the input empty?");
            } else {
                println!("✅ All vocabulary usages are valid ({checked}).");
            }
        } else {
            println!("({checked})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_from_path() {
        assert_eq!(Format::from_path("a.nt"), Some(Format::NTriples));
        assert_eq!(Format::from_path("a.nq.gz"), Some(Format::NQuads));
        assert_eq!(Format::from_path("dir.v1/a.ttl"), Some(Format::Turtle));
        assert_eq!(Format::from_path("a.TRIG"), Some(Format::TriG));
        assert_eq!(Format::from_path("a.rdf"), None);
        assert_eq!(Format::from_path("-"), None);
    }

    #[test]
    fn format_names() {
        for (s, f) in [("nt", Format::NTriples), ("n-quads", Format::NQuads), ("ttl", Format::Turtle), ("trig", Format::TriG)] {
            assert_eq!(Format::parse(s), Some(f));
        }
        assert_eq!(Format::parse("rdfxml"), None);
    }

    #[test]
    fn gzip_is_detected_by_content() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("rvv_gz_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("no-extension");
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(b"<urn:a> <urn:p> <urn:o> <urn:g> .\n").unwrap();
        std::fs::write(&path, enc.finish().unwrap()).unwrap();
        let (mut reader, gzip) = open(path.to_str().unwrap()).unwrap();
        let mut text = String::new();
        reader.read_to_string(&mut text).unwrap();
        assert!(gzip);
        assert!(text.starts_with("<urn:a>"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
