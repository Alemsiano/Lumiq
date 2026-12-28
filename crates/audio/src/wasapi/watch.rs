//! Los callbacks solo encolan un aviso. El propietario reconstruye en su hilo.
use super::*;
use windows::core::{BOOL, PCWSTR};

#[implement(IAudioSessionNotification, IAudioSessionEvents, IMMNotificationClient)]
struct Notify(mpsc::SyncSender<()>);
impl Notify {
    fn change(&self) -> Result<()> {
        let _ = self.0.try_send(());
        Ok(())
    }
}
impl IAudioSessionNotification_Impl for Notify_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Result<()> {
        self.change()
    }
}
impl IAudioSessionEvents_Impl for Notify_Impl {
    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        self.change()
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        self.change()
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        self.change()
    }
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        self.change()
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Notify_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.change()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.change()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.change()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.change()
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
}

impl Audio {
    /// Registra avisos de dispositivos y sesiones, incluso sesiones aún inactivas.
    pub fn subscribe(&self) -> Result<Watch<'_>> {
        let (tx, rx) = mpsc::sync_channel(1);
        let endpoints: IMMNotificationClient = Notify(tx).into();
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
        };
        // SAFETY: registrar antes de enumerar. Guardar cada alta para deshacerla
        // en Drop si falla un dispositivo o se abandona la observación.
        unsafe {
            let devices = watch
                .devices
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let manager: IAudioSessionManager2 = devices.Item(i)?.Activate(CLSCTX_ALL, None)?;
                manager.RegisterSessionNotification(&watch.created)?;
                watch.managers.push(manager);
                let list = watch.managers.last().unwrap().GetSessionEnumerator()?;
                for j in 0..list.GetCount()? {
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
    /// Espera sin sondeo y agrupa ráfagas de cambios durante hasta 30 ms.
    pub fn changed(&mut self, timeout: Duration) -> Result<bool> {
        let start = Instant::now();
        match self.rx.recv_timeout(timeout) {
            Ok(()) => {
                std::thread::sleep(
                    Duration::from_millis(30).min(timeout.saturating_sub(start.elapsed())),
                );
                // Se instala primero el nuevo conjunto para no dejar un hueco entre ambos.
                *self = self.owner.subscribe()?;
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
