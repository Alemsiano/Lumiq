//! Utilidades de comprobación. Los nombres e identificadores solo se muestran con dispositivos.
use crate::{Audio, Capture, Duration, Result, console::Control};
use lumiq_audio::{Endpoint, Flow, Packet, Route, Selection};
use std::time::Instant;
use windows::Win32::Media::Audio::{AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_RESOURCES_INVALIDATED};

pub fn list(audio: &Audio) -> Result<()> {
    for flow in [Flow::Input, Flow::Output] {
        for d in audio.endpoints(flow)? {
            let kind = match flow {
                Flow::Input if d.microphone => "Micrófono",
                Flow::Input => "Otra entrada",
                Flow::Output => "Salida",
            };
            println!(
                "{} {} · {} · {}",
                if d.default { "*" } else { " " },
                kind,
                d.name,
                d.id
            );
        }
    }
    Ok(())
}

fn inputs(audio: &Audio) -> Result<Vec<Endpoint>> {
    Ok(audio
        .endpoints(Flow::Input)?
        .into_iter()
        .filter(|d| d.microphone)
        .collect())
}

fn duration(value: &str, max: u64) -> Result<Duration> {
    let seconds: u64 = value.parse()?;
    if !(1..=max).contains(&seconds) {
        return Err(format!("Se requieren de 1 a {max} segundos").into());
    }
    Ok(Duration::from_secs(seconds))
}

pub fn watch(audio: &Audio, seconds: &str) -> Result<()> {
    let until = Instant::now() + duration(seconds, 3600)?;
    let changes = audio.device_events()?;
    let mut mic = Route::new(Flow::Input, Selection::Latest);
    let mut output = Route::new(Flow::Output, Selection::Latest);
    let mut n = 0;
    println!("Vigilancia local sin captura. No cambia el dispositivo predeterminado de Windows.");
    loop {
        let ins = inputs(audio)?;
        let outs = audio.endpoints(Flow::Output)?;
        let a = mic.refresh(&ins);
        let b = output.refresh(&outs);
        println!(
            "Aviso {n} · Micrófonos {} · Salidas {} · Cambia entrada {a} · Cambia salida {b}",
            ins.len(),
            outs.len()
        );
        if !changes.wait(until.saturating_duration_since(Instant::now()))? {
            break;
        }
        if Instant::now() >= until {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
        n += 1;
    }
    Ok(())
}

#[derive(Default)]
struct Meter {
    frames: u64,
    peak: u16,
    energy: f64,
    gaps: u64,
    initial_flag: bool,
    bad_time: u64,
    first: Option<u64>,
    last: Option<u64>,
}
impl Meter {
    fn update(&mut self, p: Packet<'_>) {
        if self.frames == 0 {
            self.initial_flag = p.discontinuity;
        } else {
            self.gaps += u64::from(p.discontinuity);
        }
        self.frames += u64::from(p.frames);
        self.bad_time += u64::from(p.qpc.is_none());
        if let Some(t) = p.qpc {
            self.first.get_or_insert(t);
            self.last = Some(t + u64::from(p.frames) * 10_000_000 / 48_000);
        }
        if let Some(samples) = p.samples {
            for &sample in samples.iter().flatten() {
                let x = f64::from(sample);
                self.energy += x * x;
                self.peak = self.peak.max(sample.unsigned_abs());
            }
        }
    }
    fn report(&self) -> Result<()> {
        if self.frames == 0 {
            return Err("No llegaron cuadros del micrófono elegido".into());
        }
        let rms = (self.energy / (self.frames * 2) as f64).sqrt() / 32768.0;
        let elapsed = self
            .first
            .zip(self.last)
            .map(|(a, b)| format!("{} ms", b.saturating_sub(a) / 10_000))
            .unwrap_or_else(|| "no disponible".into());
        println!(
            "{} cuadros a 48 kHz · RMS {:.1} dBFS · pico {:.1} dBFS · marca inicial {} · saltos {} · errores de reloj {} · tramo QPC {}",
            self.frames,
            crate::spectrum::db(rms),
            crate::spectrum::db(f64::from(self.peak) / 32768.0),
            self.initial_flag,
            self.gaps,
            self.bad_time,
            elapsed
        );
        if self.peak <= 2 || crate::spectrum::db(rms) < -85.0 {
            println!("Nivel cercano al silencio. No se ha confirmado señal acústica.");
        }
        Ok(())
    }
}

pub fn measure(audio: &Audio, mode: &str, seconds: &str) -> Result<()> {
    let span = duration(seconds, 60)?;
    let policy = match mode {
        "sistema" => Selection::Default,
        "nuevo" => Selection::Latest,
        id => Selection::Fixed(id.to_owned()),
    };
    let changes = audio.device_events()?;
    let mut route = Route::new(Flow::Input, policy);
    let cancel = Control::install()?;
    let mut stream = None;
    let mut meter = Meter::default();
    let mut refresh = true;
    let mut retries = 0;
    let mut segments = 0;
    let until = Instant::now() + span;
    while Instant::now() < until && !cancel.cancelled() {
        if refresh {
            let changed = route.refresh(&inputs(audio)?);
            if changed && stream.take().is_some() {
                if meter.frames > 0 {
                    meter.report()?;
                }
                meter = Meter::default();
            }
            if stream.is_none() {
                let Some(id) = route.selected() else {
                    if segments == 0 {
                        return Err("La entrada no está disponible como micrófono".into());
                    }
                    eprintln!("Entrada ausente. Captura en pausa.");
                    while Instant::now() < until && !cancel.cancelled() {
                        if changes.wait(
                            until
                                .saturating_duration_since(Instant::now())
                                .min(Duration::from_millis(250)),
                        )? {
                            break;
                        }
                    }
                    continue;
                };
                eprintln!(
                    "CAPTURA ACTIVA · Micrófono · Solo estadísticas en memoria · Tramo {}",
                    segments + 1
                );
                match audio.microphone(id) {
                    Ok(input) => {
                        stream = Some(input);
                        segments += 1;
                    }
                    Err(e) if transient(&e) && retries < 3 => {
                        refresh = true;
                        retries += 1;
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }
        let Some(input) = stream.as_mut() else { break };
        let slice = until
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(250));
        match Capture::read_until_change(
            std::slice::from_mut(input),
            slice,
            Some(&changes),
            |_, p| meter.update(p),
        ) {
            Ok(changed) => {
                refresh = changed;
                retries = 0;
            }
            Err(e) if transient(&e) && retries < 3 => {
                drop(stream.take());
                if meter.frames > 0 {
                    meter.report()?;
                }
                meter = Meter::default();
                refresh = true;
                retries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.into()),
        }
    }
    let stream_open = stream.is_some();
    drop(stream);
    eprintln!("Captura de micrófono finalizada.");
    if meter.frames > 0 || segments == 0 || stream_open {
        meter.report()?;
    }
    Ok(())
}

fn transient(e: &windows::core::Error) -> bool {
    matches!(
        e.code(),
        AUDCLNT_E_DEVICE_INVALIDATED | AUDCLNT_E_RESOURCES_INVALIDATED
    )
}
