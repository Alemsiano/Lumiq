//! Emisor temporal para el ensayo de aislamiento, sin persistencia de volumen.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

impl Audio {
    /// Emite un tono de diagnóstico suave en una sesión propia durante un máximo de 15 s.
    /// El proceso de prueba puede interrumpirlo al cerrar la tubería de control.
    pub fn probe_tone(&self, high: bool, stop: &AtomicBool, ready: impl FnOnce()) -> Result<()> {
        let event = Handle::event()?;
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_NOPERSIST;
        let mut cycle = [[0i16; 2]; 96];
        for (j, frame) in cycle.iter_mut().enumerate() {
            let f = if high { 2.0 } else { 1.0 };
            let value =
                (256.0 * (std::f64::consts::TAU * f * j as f64 / 96.0).sin()).round() as i16;
            *frame = [value, value];
        }
        let mut cursor = 0;
        // SAFETY: sesión GUID nueva en modo compartido con formato explícito.
        // El evento, el cliente y su servicio viven hasta Stop, en orden inverso de cierre.
        unsafe {
            let endpoint = self
                .devices()?
                .GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None)?;
            let id = CoCreateGuid()?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 400_000, 0, &PCM, Some(&id))?;
            client.SetEventHandle(event.0)?;
            let output: IAudioRenderClient = client.GetService()?;
            let capacity = client.GetBufferSize()?;
            let mut fill = |n: u32| -> Result<()> {
                if n == 0 {
                    return Ok(());
                }
                // WASAPI concede exactamente n cuadros libres. Inicializar toda la
                // región antes de ReleaseBuffer sin leer memoria aún no inicializada.
                let dst = output.GetBuffer(n)?.cast::<[i16; 2]>();
                for i in 0..n as usize {
                    dst.add(i).write_unaligned(cycle[cursor]);
                    cursor = (cursor + 1) % cycle.len();
                }
                output.ReleaseBuffer(n, 0)
            };
            fill(capacity)?;
            client.Start()?;
            ready();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(15) && !stop.load(Ordering::Relaxed) {
                match WaitForSingleObject(event.0, 200) {
                    WAIT_OBJECT_0 => fill(capacity.saturating_sub(client.GetCurrentPadding()?))?,
                    WAIT_TIMEOUT => (),
                    _ => return Err(Error::from_thread()),
                }
            }
            client.Stop()
        }
    }
}
