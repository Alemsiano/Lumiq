use crate::{
    Audio, Capture, Duration, Level, Result, Session,
    console::Control,
    rules::{self, Channel, Rules},
    spectrum::db,
};
use std::{collections::HashMap, io::IsTerminal, time::Instant};

type Key = (u32, u64);

fn key(value: &str) -> Result<Key> {
    let (pid, stamp) = value
        .split_once(':')
        .ok_or("Indica el ID completo que aparece en sesiones")?;
    let k = (pid.parse()?, stamp.parse()?);
    if k.0 == 0 || k.1 == 0 {
        return Err("ID de proceso no válido".into());
    }
    Ok(k)
}

fn duration(value: &str) -> Result<Duration> {
    let seconds: u64 = value.parse()?;
    if !(1..=60).contains(&seconds) {
        return Err("Duración permitida de 1 a 60 segundos".into());
    }
    Ok(Duration::from_secs(seconds))
}

fn adjustment(value: &str) -> Result<Level> {
    if value == "silencio" {
        return Ok(Level::MUTE);
    }
    let pct: u8 = value.parse()?;
    if pct > 100 {
        return Err("El porcentaje debe estar entre 0 y 100".into());
    }
    Ok(Level {
        gain: f32::from(pct) / 100.0,
        muted: false,
    })
}

fn source<'a>(audio: &'a Audio, id: &str) -> Result<Session<'a>> {
    let wanted = key(id)?;
    audio
        .sessions()?
        .into_iter()
        .find(|s| s.key() == wanted)
        .ok_or_else(|| "La fuente ya no está activa. Vuelve a consultar sesiones".into())
}

pub fn list(audio: &Audio) -> Result<()> {
    let rules = Rules::load(&rules::folder()?)?;
    println!("ID temporal                  Volumen  Silencio  Canal          Aplicación");
    for s in audio.sessions()? {
        let (pid, stamp) = s.key();
        let Ok(level) = s.level() else { continue };
        println!(
            "{:<28} {:>4.0}%    {:<8}  {:<13}  {}",
            format!("{pid}:{stamp}"),
            level.gain * 100.0,
            if level.muted { "Sí" } else { "No" },
            rules.get(s.path()).map_or("Sin asignar", Channel::name),
            s.path().file_name().unwrap_or_default().to_string_lossy()
        );
    }
    Ok(())
}

pub fn assign(audio: &Audio, id: &str, name: &str) -> Result<()> {
    let channel = if name == "quitar" {
        None
    } else {
        Some(name.parse::<Channel>()?)
    };
    let session = source(audio, id)?;
    Rules::assign(&rules::folder()?, session.path(), channel)?;
    println!("Asignación local actualizada. No habilita la captura.");
    Ok(())
}

enum Target {
    Process(Key),
    Group(Channel),
}

impl Target {
    fn parse(value: &str) -> Result<Self> {
        if value.contains(':') {
            Ok(Self::Process(key(value)?))
        } else {
            Ok(Self::Group(value.parse()?))
        }
    }
    fn matches(&self, rules: &Rules, s: &Session<'_>) -> bool {
        match self {
            Self::Process(k) => s.key() == *k,
            Self::Group(channel) => rules.get(s.path()) == Some(*channel),
        }
    }
}

pub fn adjust(audio: &Audio, target: &str, level: &str, seconds: &str) -> Result<()> {
    let target = Target::parse(target)?;
    let factor = adjustment(level)?;
    let duration = duration(seconds)?;
    let dir = rules::folder()?;
    let _lock = rules::lock(&dir, "escucha.lock")?;
    let rules = Rules::load(&dir)?;
    let cancel = Control::install()?;
    let mut watch = audio.subscribe()?;
    let mut held = HashMap::new();
    let deadline = Instant::now() + duration;
    println!("Ajuste temporal de escucha. Ctrl+C restaura los niveles. Captura apagada.");
    loop {
        for mut s in audio.sessions()? {
            if !target.matches(&rules, &s) {
                continue;
            }
            let id = s.instance()?;
            if held.contains_key(&id) {
                continue;
            }
            let initial = s.level()?;
            let (app, group) = match target {
                Target::Process(_) => (factor, Level::UNITY),
                Target::Group(_) => (Level::UNITY, factor),
            };
            let level = initial.mix(app, group).ok_or("Nivel de sesión no válido")?;
            s.apply(level)?;
            held.insert(id, s);
        }
        if held.is_empty() {
            return Err("El destino no contiene sesiones activas".into());
        }
        // No escribir de nuevo al recibir nuestros propios eventos. Las nuevas
        // instancias del grupo se ajustan una vez. Nunca se opera sobre otro PID reutilizado.
        while !cancel.cancelled() && Instant::now() < deadline {
            let wait = deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(250));
            if watch.changed(wait)? {
                break;
            }
        }
        if cancel.cancelled() || Instant::now() >= deadline {
            break;
        }
    }
    for s in held.values_mut() {
        s.restore()?;
    }
    println!("Ajuste finalizado. Se respetan los cambios externos.");
    Ok(())
}

pub fn meter(audio: &Audio, id: &str, seconds: &str) -> Result<()> {
    let duration = duration(seconds)?;
    let s = source(audio, id)?;
    if !std::io::stderr().is_terminal() {
        return Err("Para medir una aplicación se necesita un terminal visible".into());
    }
    eprintln!(
        "CAPTURA ACTIVA · {} y sus procesos hijo · Sin archivo",
        s.path().file_name().unwrap_or_default().to_string_lossy()
    );
    let mut stream = [s.capture_tree()?];
    let mut frames = 0u64;
    let mut missing = 0;
    let mut power = 0.0;
    let mut peak = 0u16;
    Capture::read_for(&mut stream, duration, |_, p| {
        frames += u64::from(p.frames);
        missing += u64::from(p.discontinuity || p.qpc.is_none());
        if let Some(samples) = p.samples {
            for &v in samples.iter().flatten() {
                let x = f64::from(v);
                power += x * x;
                peak = peak.max(v.unsigned_abs());
            }
        }
    })?;
    drop(stream);
    eprintln!("Captura finalizada.");
    if frames == 0 {
        return Err("No llegaron paquetes de la fuente elegida".into());
    }
    println!(
        "{frames} cuadros · RMS {:.1} dBFS · pico {:.1} dBFS · avisos de tiempo {missing}",
        db((power / (frames * 2) as f64).sqrt() / 32768.0),
        db(f64::from(peak) / 32768.0)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_alone_is_insufficient() {
        assert_eq!(key("1024:452081").unwrap(), (1024, 452081));
        for id in ["1024", "0:1", "1:0", "-1:123", "x:2", "1:2:3"] {
            assert!(key(id).is_err());
        }
    }
    #[test]
    fn refuse_unbounded_or_amplified_adjustments() {
        assert!(duration("0").is_err());
        assert!(duration("61").is_err());
        assert!(adjustment("101").is_err());
        assert!(adjustment("-1").is_err());
        assert_eq!(adjustment("50").unwrap().gain, 0.5);
        assert_eq!(adjustment("silencio").unwrap(), Level::MUTE);
        assert_eq!(adjustment("100").unwrap(), Level::UNITY);
    }
}
