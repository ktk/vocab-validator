use clap::{Parser, Subcommand};

mod validate;
mod vocab;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Validates the vocabulary usage of RDF files (N-Triples, N-Quads, Turtle, TriG; gzip is detected)
    ///
    /// Exit codes: 0 valid, 1 invalid terms (with --strict also https://schema.org/),
    /// 2 an input could not be read or parsed completely (skipped lines, syntax error).
    Validate {
        /// Input files ('-' for stdin; default: stdin)
        #[arg(default_value = "-")]
        inputs: Vec<String>,

        /// Format for all inputs: ntriples, nquads, turtle or trig (default: from the file
        /// extension, otherwise N-Quads line by line, which also reads N-Triples)
        #[arg(short, long, value_parser = parse_format)]
        format: Option<validate::Format>,

        /// Print the result as JSON (per file: triples checked, invalid, https, unknown, skipped lines)
        #[arg(long)]
        json: bool,

        /// Treat https://schema.org/ terms as errors (exit 1)
        #[arg(long)]
        strict: bool,
    },

    /// Fetches the latest @zazuko/rdf-vocabularies from NPM and rebuilds the local cache
    UpdateVocabs,
}

fn parse_format(s: &str) -> Result<validate::Format, String> {
    validate::Format::parse(s)
        .ok_or_else(|| format!("unknown format '{s}' (ntriples, nquads, turtle, trig)"))
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Validate {
            inputs,
            format,
            json,
            strict,
        } => {
            let code = validate::run_validation(
                &inputs,
                &validate::Options {
                    format,
                    json,
                    strict,
                },
            )?;
            std::process::exit(code);
        }
        Commands::UpdateVocabs => {
            vocab::update_vocabs()?;
            eprintln!("Vocabulary cache updated successfully.");
        }
    }

    Ok(())
}
