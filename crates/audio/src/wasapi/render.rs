//! Emisor temporal para el ensayo de aislamiento, sin persistencia de volumen.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Flujo compartido de diagnóstico. Las pruebas de conexión envían silencio.
pub struct OutputProbe<'a> {
    _audio: &'a Audio,
    output: IAudioRenderClient,
    client: IAudioClient,
    event: Handle,
    capacity: u32,
    cycle: Option<[[i16; 2]; 96]>,
    cursor: usize,
}

impl Audio {
    /// Abre una salida activa por su identidad, sin sonido ni ajuste de volumen.
    pub fn silent_output(&self, id: &str) -> Result<OutputProbe<'_>> {
        OutputProbe::open(self, self.endpoint(id, Flow::Output)?, None, None)
    }

    /// Emite un tono de diagnóstico suave en una sesión propia durante un máximo de 15 s.
    /// El proceso de prueba puede interrumpirlo al cerrar la tubería de control.
    pub fn probe_tone(&self, high: bool, stop: &AtomicBool, ready: impl FnOnce()) -> Result<()> {
        self.probe_tone_on(None, high, stop, ready)
    }

    /// Selecciona explícitamente una salida para el ensayo de dos mezclas.
    /// Si se especifica una ruta, nunca se redirige a otra.
    pub fn probe_tone_on(
        &self,
        id: Option<&str>,
        high: bool,
        stop: &AtomicBool,
        ready: impl FnOnce(),
    ) -> Result<()> {
        let endpoint = match id {
            Some(id) => self.endpoint(id, Flow::Output)?,
            // SAFETY: consulta del destino multimedia en el apartamento de Audio.
            None => unsafe {
                self.devices()?
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            },
        };
        let mut cycle = [[0i16; 2]; 96];
        for (j, frame) in cycle.iter_mut().enumerate() {
            let f = if high { 2.0 } else { 1.0 };
            let value =
                (256.0 * (std::f64::consts::TAU * f * j as f64 / 96.0).sin()).round() as i16;
            *frame = [value, value];
        }
        let mut probe = OutputProbe::open(self, endpoint, Some(cycle), None)?;
        ready();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15) && !stop.load(Ordering::Relaxed) {
            probe.pump(Duration::from_millis(200), None)?;
        }
        Ok(())
    }
}

impl<'a> OutputProbe<'a> {
    fn open(
        audio: &'a Audio,
        endpoint: IMMDevice,
        cycle: Option<[[i16; 2]; 96]>,
        shared: Option<GUID>,
    ) -> Result<Self> {
        let event = Handle::event()?;
        let mut flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_NOPERSIST;
        if shared.is_some() {
            flags |= AUDCLNT_STREAMFLAGS_CROSSPROCESS;
        }
        // SAFETY: cliente y servicio en el mismo apartamento, formato PCM fijo y
        // evento válido hasta después de soltar el último cliente.
        unsafe {
            let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
            let id = match shared {
                Some(id) => id,
                None => CoCreateGuid()?,
            };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 400_000, 0, &PCM, Some(&id))?;
            client.SetEventHandle(event.0)?;
            let output: IAudioRenderClient = client.GetService()?;
            let capacity = client.GetBufferSize()?;
            let mut probe = Self {
                _audio: audio,
                output,
                client,
                event,
                capacity,
                cycle,
                cursor: 0,
            };
            probe.fill(capacity)?;
            probe.client.Start()?;
            Ok(probe)
        }
    }

    fn fill(&mut self, n: u32) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        // SAFETY: se solicitan solo cuadros libres. Se escribe toda la región
        // o se entrega como silencio sin leerla. Liberación en este mismo hilo.
        unsafe {
            let dst = self.output.GetBuffer(n)?.cast::<[i16; 2]>();
            let flags = if let Some(cycle) = &self.cycle {
                for i in 0..n as usize {
                    dst.add(i).write_unaligned(cycle[self.cursor]);
                    self.cursor = (self.cursor + 1) % cycle.len();
                }
                0
            } else {
                AUDCLNT_BUFFERFLAGS_SILENT.0 as u32
            };
            self.output.ReleaseBuffer(n, flags)
        }
    }

    /// Espera espacio o cambio de dispositivo. Devuelve cuadros entregados tras
    /// el arranque y si la ruta debe comprobarse de nuevo.
    pub fn pump(
        &mut self,
        duration: Duration,
        changes: Option<&DeviceEvents<'_>>,
    ) -> Result<(u64, bool)> {
        let mut handles = [self.event.0; 2];
        let count = if let Some(change) = changes {
            handles[0] = change.handle();
            2
        } else {
            1
        };
        let mut frames = 0;
        let start = Instant::now();
        while let Some(left) = duration.checked_sub(start.elapsed()) {
            let ms = left.as_millis().clamp(1, 1000) as u32;
            // SAFETY: el flujo y la suscripción siguen prestados durante la espera.
            match unsafe { WaitForMultipleObjects(&handles[..count], false, ms) } {
                WAIT_TIMEOUT => continue,
                WAIT_OBJECT_0 if count == 2 => return Ok((frames, true)),
                WAIT_EVENT(i) if i as usize == count - 1 => {
                    // SAFETY: el cliente está iniciado y solo este hilo escribe.
                    let n = self
                        .capacity
                        .saturating_sub(unsafe { self.client.GetCurrentPadding()? });
                    self.fill(n)?;
                    frames += u64::from(n);
                    if self.cycle.is_some() {
                        break;
                    }
                }
                _ => return Err(Error::from_thread()),
            }
        }
        Ok((frames, false))
    }
}

impl Drop for OutputProbe<'_> {
    fn drop(&mut self) {
        // SAFETY: el cliente y su evento siguen vivos en el hilo de apertura.
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        process::{Command, Stdio},
    };

    #[test]
    #[ignore = "Requiere una salida multimedia. Dos procesos abren la misma sesión silenciosa"]
    fn shared_session() {
        const KEY: &str = "LUMIQ_SHARED_PROBE";
        let audio = Audio::new().unwrap();
        // SAFETY: la salida se abre en el apartamento de Audio. El GUID es
        // efímero y común solo a estos dos participantes de prueba.
        let endpoint = unsafe {
            audio
                .devices()
                .unwrap()
                .GetDefaultAudioEndpoint(eRender, eMultimedia)
                .unwrap()
        };
        if let Ok(value) = std::env::var(KEY) {
            let id = GUID::from_u128(value.parse().unwrap());
            let _probe = OutputProbe::open(&audio, endpoint, None, Some(id)).unwrap();
            println!("LISTO");
            std::io::stdout().flush().unwrap();
            let _ = std::io::stdin().read(&mut [0]);
            return;
        }
        // SAFETY: COM inicializado. GetService se libera antes de la salida.
        let id = unsafe { CoCreateGuid().unwrap() };
        let probe = OutputProbe::open(&audio, endpoint, None, Some(id)).unwrap();
        // SAFETY: el cliente activo pertenece a este hilo y admite IAudioSessionControl.
        let control: IAudioSessionControl = unsafe { probe.client.GetService().unwrap() };
        let control2: IAudioSessionControl2 = control.cast().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "wasapi::render::tests::shared_session",
                "--nocapture",
            ])
            .env(KEY, id.to_u128().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains("LISTO") {
            line.clear();
            assert_ne!(output.read_line(&mut line).unwrap(), 0);
        }
        let mut pid = 0;
        // SAFETY: el puntero de salida y la interfaz están vivos durante la llamada.
        let status = unsafe { (control2.vtable().GetProcessId)(control2.as_raw(), &mut pid) };
        println!("GetProcessId devolvió 0x{:08X} con dos clientes", status.0);
        let rejected = single_pid(&control2).is_err() && audio.session(control).is_err();
        drop(child.stdin.take());
        std::io::copy(&mut output, &mut std::io::sink()).unwrap();
        assert!(child.wait().unwrap().success());
        assert_eq!(status, HRESULT(0x0889000d));
        assert!(rejected);
    }
}
