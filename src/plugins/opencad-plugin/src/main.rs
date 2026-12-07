use anyhow::{Context, Result};
use clap::Parser;
use electric_opencad_plugin::{calculate, CalculationInput};
use std::{fs, io::{self, Read}};

#[derive(Debug, Parser)]
#[command(
    name = "electric-opencad-plugin",
    version,
    about = "Calcula um circuito elétrico a partir de JSON"
)]
struct Cli {
    /// Arquivo JSON de entrada. Se omitido, lê o JSON da entrada padrão.
    #[arg(short, long, value_name = "ARQUIVO")]
    input: Option<String>,
}

fn read_input(cli: &Cli) -> Result<String> {
    match &cli.input {
        Some(path) => fs::read_to_string(path)
            .with_context(|| format!("erro ao ler arquivo de entrada: {path}")),
        None => {
            let mut json = String::new();
            io::stdin()
                .read_to_string(&mut json)
                .context("erro ao ler JSON da entrada padrão")?;
            Ok(json)
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let json = read_input(&cli)?;
    let input: CalculationInput =
        serde_json::from_str(&json).context("JSON de entrada inválido")?;
    let report = calculate(input).context("cálculo não realizado")?;

    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("erro: {error:#}");
        std::process::exit(1);
    }
}
