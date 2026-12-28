//! Inventario local de endpoints y señal de cambio independiente de los faders.
use super::*;
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::Arc,
};
use windows::{
    Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
    core::{HSTRING, PCWSTR},
};

/// Dirección de un endpoint de Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Fuente de entrada.
    Input,
    /// Destino de reproducción.
    Output,
}
impl Flow {
    fn raw(self) -> EDataFlow {
        match self {
            Self::Input => eCapture,
            Self::Output => eRender,
        }
    }
}

/// Identidad estable y etiqueta de un endpoint activo. Solo para uso local.
#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// Identificador opaco de Core Audio, no el nombre ni un índice efímero.
    pub id: String,
    /// Etiqueta presentada por el controlador del dispositivo.
    pub name: String,
    /// Entrada o salida.
    pub flow: Flow,
    /// Seleccionado actualmente por Windows para el rol multimedia.
    pub default: bool,
    /// El controlador identifica la entrada como micrófono o auriculares con micrófono.
    pub microphone: bool,
}

fn id_of(endpoint: &IMMDevice) -> Result<String> {
    // SAFETY: GetId devuelve una cadena UTF-16 terminada en cero, asignada
    // con CoTaskMemAlloc. Se libera también ante error de decodificación.
    unsafe {
        let raw = endpoint.GetId()?;
        if raw.is_null() {
            return Err(Error::from(E_POINTER));
        }
        let result = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        result.map_err(|_| Error::from(E_INVALIDARG))
    }
}

fn friendly_name(endpoint: &IMMDevice) -> Result<String> {
    // SAFETY: almacén de solo lectura, PROPVARIANT propietario y cadena
    // devuelta por PropVariantToStringAlloc liberada con el asignador de COM.
    unsafe {
        let value = endpoint
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&PKEY_Device_FriendlyName)?;
        let raw = PropVariantToStringAlloc(&value)?;
        if raw.is_null() {
            return Err(Error::from(E_POINTER));
        }
        let text = String::from_utf16_lossy(raw.as_wide());
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(text)
    }
}

pub(super) fn is_microphone(device: &IMMDevice) -> Result<bool> {
    // SAFETY: se lee una propiedad del endpoint activo y se comprueba su tipo.
    unsafe {
        let value = device
            .OpenPropertyStore(STGM_READ)?
            .GetValue(&PKEY_AudioEndpoint_FormFactor)?;
        let kind = EndpointFormFactor(PropVariantToUInt32(&value)? as i32);
        Ok(kind == Microphone || kind == Headset)
    }
}

impl Audio {
    /// Enumera dispositivos activos de una dirección. No abre flujos.
    pub fn endpoints(&self, flow: Flow) -> Result<Vec<Endpoint>> {
        let devices = self.devices()?;
        // SAFETY: se mantiene el enumerador durante todas las consultas. Un
        // dispositivo retirado en mitad de la enumeración no es seleccionable.
        unsafe {
            let default = devices
                .GetDefaultAudioEndpoint(flow.raw(), eMultimedia)
                .and_then(|e| id_of(&e))
                .ok();
            let list = devices.EnumAudioEndpoints(flow.raw(), DEVICE_STATE_ACTIVE)?;
            let mut result = Vec::new();
            for i in 0..list.GetCount()? {
                let Ok(d) = list.Item(i) else { continue };
                let Ok(id) = id_of(&d) else { continue };
                result.push(Endpoint {
                    microphone: flow == Flow::Input && is_microphone(&d).unwrap_or(false),
                    default: default.as_ref() == Some(&id),
                    id,
                    flow,
                    name: friendly_name(&d).unwrap_or_else(|_| "Dispositivo sin nombre".into()),
                });
            }
            Ok(result)
        }
    }

    pub(super) fn endpoint(&self, id: &str, flow: Flow) -> Result<IMMDevice> {
        if id.is_empty() || id.contains('\0') {
            return Err(Error::from(E_INVALIDARG));
        }
        // SAFETY: la cadena UTF-16 vive toda la consulta. Se verifica el sentido
        // real para no convertir una selección de micrófono en loopback de salida.
        unsafe {
            let device = self.devices()?.GetDevice(&HSTRING::from(id))?;
            let dir: IMMEndpoint = device.cast()?;
            if dir.GetDataFlow()? != flow.raw() || device.GetState()? != DEVICE_STATE_ACTIVE {
                return Err(Error::from(AUDCLNT_E_DEVICE_INVALIDATED));
            }
            Ok(device)
        }
    }

    /// Registra primero el callback para que la primera enumeración no deje huecos.
    pub fn device_events(&self) -> Result<DeviceEvents<'_>> {
        let devices = self.devices()?;
        let change = DeviceChange::new()?;
        let event = Arc::clone(&change.0);
        let callback: IMMNotificationClient = change.into();
        // SAFETY: la suscripción retiene callback hasta la baja en Drop.
        unsafe {
            devices.RegisterEndpointNotificationCallback(&callback)?;
        }
        Ok(DeviceEvents {
            _audio: self,
            devices,
            callback,
            event,
        })
    }
}

#[implement(IMMNotificationClient)]
struct DeviceChange(Arc<OwnedHandle>);
impl DeviceChange {
    fn new() -> Result<Self> {
        // SAFETY: evento anónimo de reinicio automático. El handle creado
        // correctamente pasa a un único propietario compartido con el callback.
        unsafe {
            let raw = CreateEventW(None, false, false, None)?;
            Ok(Self(Arc::new(OwnedHandle::from_raw_handle(raw.0))))
        }
    }

    fn signal(&self) -> Result<()> {
        // SAFETY: el Arc mantiene el evento vivo. No se bloquea el hilo de Windows.
        unsafe { SetEvent(HANDLE(self.0.as_raw_handle())) }
    }
}
impl IMMNotificationClient_Impl for DeviceChange_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.signal()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.signal()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.signal()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if role == eMultimedia {
            self.signal()?;
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Señal coalescida de conexión, retirada y cambio del dispositivo multimedia.
pub struct DeviceEvents<'a> {
    _audio: &'a Audio,
    devices: IMMDeviceEnumerator,
    callback: IMMNotificationClient,
    event: Arc<OwnedHandle>,
}

impl DeviceEvents<'_> {
    pub(super) fn handle(&self) -> HANDLE {
        HANDLE(self.event.as_raw_handle())
    }

    /// Espera un cambio real, sin volver a enumerar periódicamente los dispositivos.
    pub fn wait(&self, timeout: Duration) -> Result<bool> {
        let ms = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        // SAFETY: self mantiene vivo el handle durante la espera.
        match unsafe { WaitForSingleObject(self.handle(), ms) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            _ => Err(Error::from_thread()),
        }
    }
}

impl Drop for DeviceEvents<'_> {
    fn drop(&mut self) {
        // SAFETY: la baja se hace en el hilo propietario antes de liberar el callback.
        unsafe {
            let _ = self
                .devices
                .UnregisterEndpointNotificationCallback(&self.callback);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn com_notifications_wake_once_per_burst_and_ignore_other_roles() {
        let _audio = Audio::new().unwrap();
        let change = DeviceChange::new().unwrap();
        let event = Arc::clone(&change.0);
        let callback: IMMNotificationClient = change.into();
        let id = HSTRING::from("prueba");
        // SAFETY: interfaz COM propia y argumentos válidos. El evento sigue
        // vivo en este hilo. No se registra ni cambia un endpoint del sistema.
        unsafe {
            let signalled =
                || WaitForSingleObject(HANDLE(event.as_raw_handle()), 0) == WAIT_OBJECT_0;
            callback
                .OnDefaultDeviceChanged(eCapture, eCommunications, &id)
                .unwrap();
            assert!(!signalled());
            callback.OnDeviceAdded(&id).unwrap();
            callback
                .OnDeviceStateChanged(&id, DEVICE_STATE_ACTIVE)
                .unwrap();
            assert!(signalled());
            assert!(!signalled());
            callback
                .OnDeviceStateChanged(&id, DEVICE_STATE_UNPLUGGED)
                .unwrap();
            assert!(signalled());
            callback.OnDeviceRemoved(&id).unwrap();
            assert!(signalled());
            callback
                .OnDefaultDeviceChanged(eRender, eMultimedia, PCWSTR::null())
                .unwrap();
            assert!(signalled());
        }
    }
}
