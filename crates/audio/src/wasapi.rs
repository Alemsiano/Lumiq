use crate::Level;
use std::{
    marker::PhantomData,
    mem::ManuallyDrop,
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::{
            Com::{StructuredStorage::*, *},
            Threading::*,
            Variant::VT_BLOB,
        },
    },
    core::{Error, GUID, HRESULT, Interface, PWSTR, Ref, Result, implement},
};

mod capture;
mod devices;
mod render;
mod tree;
mod watch;
pub use capture::{Capture, Packet};
pub use devices::{DeviceEvents, Endpoint, Flow};
pub use render::OutputProbe;
pub use watch::Watch;

/// Apartamento COM del hilo de audio. No se puede enviar a otro hilo.
pub struct Audio {
    apartment: PhantomData<Rc<()>>,
    roots: std::cell::RefCell<Vec<u32>>,
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Handle es propietario único de un handle abierto correctamente.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl Handle {
    fn event() -> Result<Self> {
        // SAFETY: evento anónimo de reinicio automático, sin punteros prestados.
        unsafe { CreateEventW(None, false, false, None).map(Self) }
    }

    fn ensure_alive(&self) -> Result<()> {
        // SAFETY: handle de proceso con SYNCHRONIZE, vigente en este préstamo.
        match unsafe { WaitForSingleObject(self.0, 0) } {
            WAIT_TIMEOUT => Ok(()),
            WAIT_OBJECT_0 => Err(Error::new(E_ABORT, "El proceso ha terminado")),
            _ => Err(Error::from_thread()),
        }
    }
}

// Puede desaparecer una salida entre EnumAudioEndpoints y Activate.
// Omitir solo invalidaciones conocidas. Los demás errores siguen siendo visibles.
fn available<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e)
            if matches!(
                e.code(),
                AUDCLNT_E_DEVICE_INVALIDATED | AUDCLNT_E_RESOURCES_INVALIDATED
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

impl Audio {
    /// Inicializa COM MTA. Crear antes de enumerar o iniciar un flujo.
    pub fn new() -> Result<Self> {
        // SAFETY: COM se equilibra en Drop en este mismo hilo, también con S_FALSE.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self {
            apartment: PhantomData,
            roots: Default::default(),
        })
    }

    fn devices(&self) -> Result<IMMDeviceEnumerator> {
        // SAFETY: apartamento activo, CLSID del enumerador del sistema.
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) }
    }

    /// Instantánea de las sesiones activas de reproducción con un solo proceso identificable.
    /// Si una fuente se cierra o deniega acceso se omite, sin ampliar la captura.
    pub fn sessions(&self) -> Result<Vec<Session<'_>>> {
        let mut sessions = Vec::new();
        // SAFETY: el apartamento y cada colección viven durante la enumeración.
        // Los índices pertenecen a sus respectivas colecciones y se comprueba cada HRESULT.
        unsafe {
            let devices = self
                .devices()?
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let Some(manager) = available(
                    devices
                        .Item(i)?
                        .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None),
                )?
                else {
                    continue;
                };
                let Some(list) = available(manager.GetSessionEnumerator())? else {
                    continue;
                };
                let Some(count) = available(list.GetCount())? else {
                    continue;
                };
                for j in 0..count {
                    let Ok(session) = list.GetSession(j).and_then(|s| self.session(s)) else {
                        continue;
                    };
                    sessions.push(session);
                }
            }
        }
        Ok(sessions)
    }

    fn session(&self, session: IAudioSessionControl) -> Result<Session<'_>> {
        let control: IAudioSessionControl2 = session.cast()?;
        let pid = single_pid(&control)?;
        // SAFETY: acceso limitado a identificación y espera. No se lee memoria del proceso.
        let process = Handle(unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )?
        });
        process.ensure_alive()?;
        let mut path = vec![0u16; 32768];
        let mut n = path.len() as u32;
        let mut created = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: los punteros de salida son independientes. n está en unidades UTF-16.
        unsafe {
            GetProcessTimes(process.0, &mut created, &mut exit, &mut kernel, &mut user)?;
            QueryFullProcessImageNameW(
                process.0,
                PROCESS_NAME_FORMAT(0),
                PWSTR(path.as_mut_ptr()),
                &mut n,
            )?;
        }
        let path = PathBuf::from(
            String::from_utf16(&path[..n as usize]).map_err(|_| Error::from(E_INVALIDARG))?,
        );
        let birth = ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
        let volume = control.cast()?;
        let session = Session {
            _audio: self,
            control,
            process,
            pid,
            path,
            birth,
            volume,
            original: None,
            last: None,
        };
        session.check()?;
        Ok(session)
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        // SAFETY: el último préstamo de Audio (sesión o cliente) ya terminó.
        unsafe { CoUninitialize() }
    }
}

fn single_pid(control: &IAudioSessionControl2) -> Result<u32> {
    let mut pid = 0;
    // SAFETY: vtable de la misma interfaz y salida u32 válida. La proyección normal
    // pierde AUDCLNT_S_NO_SINGLE_PROCESS, así que se acepta exclusivamente S_OK.
    let status = unsafe { (control.vtable().GetProcessId)(control.as_raw(), &mut pid) };
    status.ok()?;
    if status != S_OK || pid == 0 {
        return Err(Error::new(
            E_ACCESSDENIED,
            "Sesión del sistema o compartida",
        ));
    }
    Ok(pid)
}

/// Sesión ligada al proceso vivo y su instante de creación. Las modificaciones
/// temporales se revierten al soltar la sesión si aún conservan el último valor.
pub struct Session<'a> {
    _audio: &'a Audio,
    control: IAudioSessionControl2,
    process: Handle,
    volume: ISimpleAudioVolume,
    path: PathBuf,
    pid: u32,
    birth: u64,
    original: Option<Level>,
    last: Option<Level>,
}

const CONTEXT: GUID = GUID::from_u128(0x6309a304_f7b4_4ff6_8d3a_a818751845e3);

impl Session<'_> {
    /// PID y marca de creación. No reutilizar esta clave para reglas persistentes.
    pub fn key(&self) -> (u32, u64) {
        (self.pid, self.birth)
    }

    /// Ruta de identidad local. No incluirla en registros ni informes públicos.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Identidad efímera de una sesión concreta para deduplicar notificaciones.
    /// El identificador puede contener información privada. No se debe exportar.
    pub fn instance(&self) -> Result<Vec<u16>> {
        // SAFETY: Core Audio entrega una cadena terminada en cero asignada con
        // el asignador COM. Se copia y libera una vez en el mismo apartamento.
        unsafe {
            let id = self.control.GetSessionInstanceIdentifier()?;
            if id.is_null() {
                return Err(Error::from(E_POINTER));
            }
            let value = id.as_wide().to_vec();
            CoTaskMemFree(Some(id.0.cast()));
            Ok(value)
        }
    }

    fn check(&self) -> Result<()> {
        self.process.ensure_alive()?;
        // SAFETY: consulta en el apartamento original sobre una referencia COM viva.
        if unsafe { self.control.GetState()? } != AudioSessionStateActive
            || single_pid(&self.control)? != self.pid
        {
            return Err(Error::new(
                E_ABORT,
                "La sesión ya no está activa o ha cambiado",
            ));
        }
        Ok(())
    }

    /// Lee el volumen de sesión. Nunca consulta ni cambia el volumen maestro del equipo.
    pub fn level(&self) -> Result<Level> {
        // SAFETY: la interfaz de volumen pertenece a esta sesión y este hilo.
        unsafe {
            Ok(Level {
                gain: self.volume.GetMasterVolume()?,
                muted: self.volume.GetMute()?.as_bool(),
            })
        }
    }

    /// Ajuste temporal para una sesión. Si otro programa cambia el nivel, ceder el control.
    pub fn apply(&mut self, target: Level) -> Result<()> {
        if !(0.0..=1.0).contains(&target.gain) {
            return Err(Error::from(E_INVALIDARG));
        }
        self.check()?;
        let current = self.level()?;
        if self.last.is_some_and(|last| last != current) {
            return Err(Error::new(E_ABORT, "El volumen cambió fuera de Lumiq"));
        }
        self.original.get_or_insert(current);
        self.last = Some(current);
        self.write(current, target)
    }

    fn write(&mut self, current: Level, target: Level) -> Result<()> {
        let mut written = current;
        // SAFETY: ganancia acotada, contexto estático, volumen de esta sesión únicamente.
        // Silenciar antes de subir la ganancia y desmutear después de ajustarla.
        unsafe {
            if !current.muted && target.muted {
                self.volume.SetMute(true, &CONTEXT)?;
                written.muted = true;
                self.last = Some(written);
            }
            if current.gain != target.gain {
                self.volume.SetMasterVolume(target.gain, &CONTEXT)?;
                written.gain = target.gain;
                self.last = Some(written);
            }
            if current.muted && !target.muted {
                self.volume.SetMute(false, &CONTEXT)?;
                self.last = Some(target);
            }
        }
        Ok(())
    }

    /// Revierte solo los campos que no han cambiado externamente.
    pub fn restore(&mut self) -> Result<()> {
        if let (Some(original), Some(last)) = (self.original, self.last) {
            let now = self.level()?;
            let target = original.restore_unchanged(last, now);
            self.write(now, target)?;
            self.original = None;
            self.last = None;
        }
        Ok(())
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

const PCM: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: WAVE_FORMAT_PCM as u16,
    nChannels: 2,
    nSamplesPerSec: 48_000,
    nAvgBytesPerSec: 192_000,
    nBlockAlign: 4,
    wBitsPerSample: 16,
    cbSize: 0,
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_currently_invalidated_endpoints_can_be_skipped() {
        for code in [
            AUDCLNT_E_DEVICE_INVALIDATED,
            AUDCLNT_E_RESOURCES_INVALIDATED,
        ] {
            assert!(available::<()>(Err(Error::from(code))).unwrap().is_none());
        }
        assert_eq!(
            available::<()>(Err(Error::from(E_ACCESSDENIED)))
                .unwrap_err()
                .code(),
            E_ACCESSDENIED
        );
        assert_eq!(available(Ok(23)).unwrap(), Some(23));
    }
}
