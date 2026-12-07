use electric_calculation::{calculate, CalculationInput};
use std::{
    env, fs,
    io::{self, Read},
    process,
};

fn main() {
    let json = match env::args().nth(1) {
        Some(path) => fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("erro ao ler entrada: {e}");
            process::exit(2)
        }),
        None => {
            let mut s = String::new();
            io::stdin().read_to_string(&mut s).unwrap_or_else(|e| {
                eprintln!("erro ao ler stdin: {e}");
                process::exit(2)
            });
            s
        }
    };
    let input: CalculationInput = serde_json::from_str(&json).unwrap_or_else(|e| {
        eprintln!("JSON inválido: {e}");
        process::exit(2)
    });
    let report = calculate(input).unwrap_or_else(|e| {
        eprintln!("cálculo não realizado: {e}");
        process::exit(1)
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).expect("serialização")
    );
}
