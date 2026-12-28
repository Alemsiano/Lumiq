//! Los callbacks solo encolan un aviso. El propietario reconstruye en su hilo.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use windows::core::{BOOL, PCWSTR};

const SESSIONS: u8 = 1;
const DEVICES: u8 = 2;

#[implement(IAudioSessionNotification, IAudioSessionEvents, IMMNotificationClient)]
struct Notify(mpsc::SyncSender<()>, Arc<AtomicU8>);
impl Notify {
    fn change(&self, reason: u8) -> Result<()> {
        self.1.fetch_or(reason, Ordering::Release);
        let _ = self.0.try_send(());
        Ok(())
    }
}
impl IAudioSessionNotification_Impl for Notify_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.change(SESSIONS)
    }
}
impl IAudioSessionEvents_Impl for Notify_Impl {
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.change(SESSIONS)
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.change(SESSIONS)
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.change(0)
    }
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        self.change(SESSIONS)
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Notify_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.change(DEVICES)
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.change(DEVICES)
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.change(DEVICES)
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.change(DEVICES)
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Suscripciones de audio. El estado del sistema se vuelve a consultar solo tras un aviso.
pub struct Watch<'a> {
    owner: &'a Audio,
    rx: mpsc::Receiver<()>,
    devices: IMMDeviceEnumerator,
    endpoints: IMMNotificationClient,
    created: IAudioSessionNotification,
    changed: IAudioSessionEvents,
    sessions: Vec<IAudioSessionControl>,
    managers: Vec<IAudioSessionManager2>,
    reasons: Arc<AtomicU8>,
    devices_changed: bool,
}

impl Audio {
    /// Registra avisos de dispositivos y sesiones, incluso sesiones aún inactivas.
    pub fn subscribe(&self) -> Result<Watch<'_>> {
        let (tx, rx) = mpsc::sync_channel(1);
        let reasons = Arc::new(AtomicU8::new(0));
        let endpoints: IMMNotificationClient = Notify(tx, Arc::clone(&reasons)).into();
        let devices = self.devices()?;
        let created = endpoints.cast()?;
        let changed = endpoints.cast()?;
        // SAFETY: se conserva una referencia fuerte al callback hasta retirar el registro.
        unsafe { devices.RegisterEndpointNotificationCallback(&endpoints)? };
        let mut watch = Watch {
            owner: self,
            rx,
            devices,
            endpoints,
            created,
            changed,
            sessions: Vec::new(),
            managers: Vec::new(),
            reasons,
            devices_changed: false,
        };
        // SAFETY: registrar antes de enumerar. Guardar cada alta para deshacerla
        // en Drop si falla un dispositivo o se abandona la observación.
        unsafe {
            let devices = watch
                .devices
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
                if available(manager.RegisterSessionNotification(&watch.created))?.is_none() {
                    continue;
                }
                watch.managers.push(manager);
                let Some(list) = available(watch.managers.last().unwrap().GetSessionEnumerator())?
                else {
                    continue;
                };
                let Some(count) = available(list.GetCount())? else {
                    continue;
                };
                for j in 0..count {
                    let Ok(session) = list.GetSession(j) else {
                        continue;
                    };
                    if session
                        .RegisterAudioSessionNotification(&watch.changed)
                        .is_ok()
                    {
                        watch.sessions.push(session);
                    }
                }
            }
        }
        Ok(watch)
    }
}
impl Watch<'_> {
    /// Indica si el último lote incluyó un cambio de dispositivo o rol.
    pub fn devices_changed(&self) -> bool {
        self.devices_changed
    }
    /// Espera sin sondeo y agrupa ráfagas de cambios durante hasta 30 ms.
    pub fn changed(&mut self, timeout: Duration) -> Result<bool> {
        let start = Instant::now();
        match self.rx.recv_timeout(timeout) {
            Ok(()) => {
                std::thread::sleep(
                    Duration::from_millis(30).min(timeout.saturating_sub(start.elapsed())),
                );
                let reason = self.reasons.swap(0, Ordering::AcqRel);
                if reason != 0 {
                    // Un cambio solo de volumen no necesita renovar todas las suscripciones.
                    let new = self.owner.subscribe()?;
                    let pending = self.reasons.load(Ordering::Acquire);
                    *self = new;
                    self.devices_changed = (reason | pending) & DEVICES != 0;
                } else {
                    self.devices_changed = false;
                }
                Ok(true)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(false),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::from(E_ABORT)),
        }
    }
}
impl Drop for Watch<'_> {
    fn drop(&mut self) {
        // SAFETY: las interfaces registradas viven hasta completar la baja, fuera
        // de los callbacks, en el hilo MTA que las obtuvo.
        unsafe {
            for s in &self.sessions {
                let _ = s.UnregisterAudioSessionNotification(&self.changed);
            }
            for m in &self.managers {
                let _ = m.UnregisterSessionNotification(&self.created);
            }
            let _ = self
                .devices
                .UnregisterEndpointNotificationCallback(&self.endpoints);
        }
    }
}
