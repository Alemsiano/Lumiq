//! Diagnóstico local de sesiones y aislamiento de audio de Lumiq.
mod isolation;
mod spectrum;
use lumiq_audio::{Audio, Capture, Level, Session};
use std::{error::Error, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Lumiq no completó la operación. {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let audio = Audio::new()?;
    match args.as_slice() {
        [cmd] if cmd == "aislamiento" => isolation::run(&audio),
        [cmd, n] if cmd == "--fuente-interna" && matches!(n.as_str(), "A" | "B") => {
            isolation::source(&audio, n == "B")
        }
        [cmd] if cmd == "sesiones" => {
            println!("Identificador temporal      Volumen  Silencio  Aplicación");
            for s in audio.sessions()? {
                let (pid, birth) = s.key();
                let level = s.level()?;
                println!(
                    "{pid}:{birth:<19} {:>4.0}%   {:<8}  {}",
                    level.gain * 100.0,
                    if level.muted { "Sí" } else { "No" },
                    s.path().file_name().unwrap_or_default().to_string_lossy()
                );
            }
            Ok(())
        }
        [] => {
            println!(
                "Lumiq Audio\n  sesiones       Lista sesiones activas\n  aislamiento    Dos tonos suaves, sin guardar audio"
            );
            Ok(())
        }
        _ => {
            Err("Comando desconocido. Ejecuta lumiq-audio sin argumentos para ver la ayuda.".into())
        }
    }
}
