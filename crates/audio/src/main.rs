//! Diagnóstico local de sesiones y aislamiento de audio de Lumiq.
#[allow(unsafe_code)]
mod console;
mod controls;
mod devices;
mod isolation;
mod rules;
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
        [cmd] if cmd == "dispositivos" => devices::list(&audio),
        [cmd, seconds] if cmd == "vigilar" => devices::watch(&audio, seconds),
        [cmd, mode, seconds] if cmd == "microfono" => {
            devices::measure(&audio, lumiq_audio::Flow::Input, mode, seconds)
        }
        [cmd, mode, seconds] if cmd == "salida" => {
            devices::measure(&audio, lumiq_audio::Flow::Output, mode, seconds)
        }
        [cmd, first, second] if cmd == "conmutar" => devices::switch_trial(&audio, first, second),
        [cmd, n] if cmd == "--fuente-interna" && matches!(n.as_str(), "A" | "B") => {
            isolation::source(&audio, n == "B")
        }
        [cmd] if cmd == "sesiones" => controls::list(&audio),
        [cmd, id, channel] if cmd == "asignar" => controls::assign(&audio, id, channel),
        [cmd, target, level, seconds] if cmd == "ajustar" => {
            controls::adjust(&audio, target, level, seconds)
        }
        [cmd, id, seconds] if cmd == "medir" => controls::meter(&audio, id, seconds),
        [] => {
            println!(
                "Lumiq Audio · Diagnóstico local
  aislamiento                           Prueba con dos tonos suaves
  dispositivos                          Muestra entradas y salidas locales
  vigilar SEGUNDOS                      Detecta conexiones, sin capturar audio
  microfono ORIGEN SEGUNDOS             Mide el micrófono sin guardar audio
  salida ORIGEN SEGUNDOS                Prueba una salida con silencio
  conmutar ID1 ID2                      Prueba A-B-A entre dos entradas o salidas
  sesiones                              Lista aplicaciones activas
  asignar ID CANAL                      Recuerda el canal del ejecutable
  ajustar ID|CANAL NIVEL SEGUNDOS       Atenúa o silencia temporalmente
  medir ID SEGUNDOS                     Mide el proceso y sus descendientes

ORIGEN admite el ID del dispositivo, sistema (predeterminado) o nuevo (cambio automático).
ID de sesiones usa PID:INICIO. Canales: juego, chat, multimedia, auxiliar, quitar.
Nivel relativo de 0 a 100 o silencio. Duración de 1 a 60 s. Sin grabar archivos."
            );
            Ok(())
        }
        _ => {
            Err("Comando desconocido. Ejecuta lumiq-audio sin argumentos para ver la ayuda.".into())
        }
    }
}
