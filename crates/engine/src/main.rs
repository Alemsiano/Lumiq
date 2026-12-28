//! Motor de diagnóstico en primer plano, sin interfaz gráfica ni adquisición de audio.
use lumiq_audio::{Audio, Flow, Route, Selection};
use std::{
    error::Error,
    time::{Duration, Instant},
};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [cmd, seconds] = args.as_slice() else {
        return Err("Uso: lumiq-engine observar SEGUNDOS".into());
    };
    let secs: u64 = seconds.parse()?;
    if cmd != "observar" || !(1..=3600).contains(&secs) {
        return Err("Usa observar y una duración de 1 a 3600 segundos".into());
    }
    let audio = Audio::new()?;
    let mut watch = audio.subscribe()?;
    let mut output = Route::new(Flow::Output, Selection::Latest);
    output.refresh(&audio.endpoints(Flow::Output)?);
    let end = Instant::now() + Duration::from_secs(secs);
    let mut changes = 0;
    println!(
        "Motor en reposo. Captura apagada. Sesiones activas: {}",
        audio.sessions()?.len()
    );
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if !watch.changed(left)? {
            break;
        }
        changes += 1;
        if watch.devices_changed() && output.refresh(&audio.endpoints(Flow::Output)?) {
            println!(
                "Nueva ruta local de salida. Disponible: {}",
                output.selected().is_some()
            );
        }
        println!(
            "Cambio {changes}. Sesiones activas: {}",
            audio.sessions()?.len()
        );
    }
    println!("Motor detenido. Actualizaciones: {changes}");
    Ok(())
}
