use super::*;
use crate::spectrum::{Reading, Window, db};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub fn source(audio: &Audio, high: bool) -> Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    std::thread::spawn(move || {
        let _ = io::stdin().read(&mut [0u8]);
        flag.store(true, Ordering::Relaxed);
    });
    audio.probe_tone(high, &stop, || {
        println!("lista");
        let _ = io::stdout().flush();
    })?;
    Ok(())
}

struct Tone(Child);
impl Tone {
    fn new(name: &str) -> Result<Self> {
        let mut child = Self(
            Command::new(std::env::current_exe()?)
                .args(["--fuente-interna", name])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let mut line = String::new();
        BufReader::new(child.0.stdout.take().ok_or("Falta salida de la fuente")?)
            .read_line(&mut line)?;
        if line.trim() != "lista" {
            return Err("No se pudo abrir el dispositivo de reproducción".into());
        }
        Ok(child)
    }

    fn session<'a>(&mut self, audio: &'a Audio) -> Result<Session<'a>> {
        for _ in 0..20 {
            let mut matches = audio
                .sessions()?
                .into_iter()
                .filter(|s| s.key().0 == self.0.id());
            if let Some(session) = matches.next() {
                if matches.next().is_some() || self.0.try_wait()?.is_some() {
                    return Err("Fuente temporal ambigua o finalizada".into());
                }
                return Ok(session);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        Err("No se encontró la sesión temporal".into())
    }
}

impl Drop for Tone {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

fn measure(captures: &mut [Capture<'_>; 2], name: &str, recording: Level) -> Result<[Reading; 2]> {
    Capture::read_for(captures, Duration::from_millis(200), |_, _| {})?;
    let mut windows = [Window::default(), Window::default()];
    let mut peaks = [0u16; 2];
    Capture::read_for(captures, Duration::from_millis(640), |i, p| {
        let level = if i == 0 { recording } else { Level::UNITY };
        for sample in p.recording_frames(level).flatten() {
            peaks[i] = peaks[i].max(sample.unsigned_abs());
        }
        windows[i].add(p)
    })?;
    let readings = windows.map(Window::finish);
    for (id, r) in ["A", "B"].into_iter().zip(readings) {
        println!(
            "{name:<14} {id}   {:>6.1}  {:>6.1}  {:>6.1}  {:>6.1}   {:>5}   {}   {}",
            db(r.rms),
            db(r.peak),
            db(r.tone[0]),
            db(r.tone[1]),
            r.frames,
            r.gaps,
            r.errors
        );
    }
    if recording.muted {
        if peaks[0] != 0 || peaks[1] == 0 || !readings[0].has_reference(0) {
            return Err("No se pudo separar el silencio de grabación de la escucha".into());
        }
        println!(
            "Solo grabación: A a cero digital, B con señal. Las cifras de la tabla son previas a este ajuste."
        );
    }
    Ok(readings)
}

pub fn run(audio: &Audio) -> Result<()> {
    println!("CAPTURA ACTIVA · Solo dos fuentes sintéticas de Lumiq. Sin micrófono, sin archivo.");
    let mut a = Tone::new("A")?;
    let mut b = Tone::new("B")?;
    let mut first = a.session(audio)?;
    let second = b.session(audio)?;
    let a0 = first.level()?;
    let b0 = second.level()?;
    let mut streams = [first.capture_tree()?, second.capture_tree()?];
    println!("Escucha A    Pista   RMS    Pico    500 Hz  1000 Hz  Cuadros Saltos Reloj");
    let stages = [
        ("100 %", Level::UNITY, Level::UNITY),
        (
            "50 %",
            Level {
                gain: 0.5,
                muted: false,
            },
            Level::UNITY,
        ),
        (
            "0 %",
            Level {
                gain: 0.0,
                muted: false,
            },
            Level::UNITY,
        ),
        ("Silencio", Level::MUTE, Level::UNITY),
        ("Recuperación", Level::UNITY, Level::UNITY),
        ("Solo pista A", Level::UNITY, Level::MUTE),
    ];
    let mut records = Vec::with_capacity(stages.len());
    for (label, target, recording) in stages {
        first.apply(target)?;
        let pair = measure(&mut streams, label, recording)?;
        if first.level()? != target || second.level()? != b0 {
            return Err("El estado de escucha cambió durante el ensayo".into());
        }
        records.push(pair);
    }
    drop(streams);
    first.restore()?;
    if first.level()? != a0 || second.level()? != b0 {
        return Err("No se pudo confirmar la restauración".into());
    }
    println!(
        "Captura finalizada. Sesiones restauradas. Niveles en dBFS, suelo de visualización −120."
    );
    verify(&records)?;
    let reference = records[0][0].tone[0];
    println!(
        "A respecto al inicio (50 %, 0 %, silencio): {:.1}, {:.1}, {:.1} dB",
        db(records[1][0].tone[0] / reference),
        db(records[2][0].tone[0] / reference),
        db(records[3][0].tone[0] / reference)
    );
    println!("Aislamiento verificado para estos procesos y esta ruta.");
    Ok(())
}

fn verify(records: &[[Reading; 2]]) -> Result<()> {
    if records.len() != 6 || !records[0][0].has_reference(0) || !records[0][1].has_reference(1) {
        return Err("Ensayo inconcluso. Faltan dos referencias completas y distinguibles".into());
    }
    let refs = [records[0][0].tone[0], records[0][1].tone[1]];
    for (i, pair) in records.iter().enumerate() {
        for (j, &r) in pair.iter().enumerate() {
            if !r.valid() {
                return Err(
                    "Ensayo inconcluso. Faltan cuadros o hay errores de continuidad".into(),
                );
            }
            if !r.isolated(j, refs) {
                return Err(
                    "Se detectó la frecuencia de otra fuente a −40 dB relativos o más".into(),
                );
            }
            if (j == 1 || i >= 4) && (!r.has_reference(j) || db(r.tone[j] / refs[j]).abs() > 1.0) {
                return Err(
                    "La referencia de control o la recuperación varió más de lo permitido".into(),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
