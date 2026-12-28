use super::*;

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(mpsc::SyncSender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        // No se transfiere una interfaz COM al hilo que espera.
        let _ = self.0.try_send(());
        Ok(())
    }
}

fn activate(pid: u32) -> Result<IAudioClient> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let blob = BLOB {
        cbSize: size_of_val(&params) as u32,
        pBlobData: std::ptr::from_mut(&mut params).cast(),
    };
    // El BLOB apunta a la pila y solo se presta. El Drop normal de windows-rs
    // llamaría a PropVariantClear, reservado para datos propiedad de COM.
    let variant = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 { blob },
                ..Default::default()
            }),
        },
    });
    let (tx, rx) = mpsc::sync_channel(1);
    let handler: IActivateAudioInterfaceCompletionHandler = Ready(tx).into();
    // SAFETY: VT_BLOB describe exactamente params, prestado durante la llamada.
    // Windows copia los parámetros de entrada. El callback ágil solo señala finalización.
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*variant),
            &handler,
        )?
    };
    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|_| Error::new(E_ABORT, "Tiempo agotado al activar captura por proceso"))?;
    let mut status = HRESULT::default();
    let mut interface = None;
    // SAFETY: operación completada, salidas distintas y válidas en el MTA original.
    unsafe {
        operation.GetActivateResult(&mut status, &mut interface)?;
    }
    status.ok()?;
    interface.ok_or_else(|| Error::from(E_POINTER))?.cast()
}

/// Vista prestada de un paquete estéreo PCM de 16 bits a 48 kHz.
pub struct Packet<'a> {
    /// Una pareja izquierda/derecha por cuadro. None indica silencio explícito.
    pub samples: Option<&'a [[i16; 2]]>,
    /// Número de cuadros, también durante silencio.
    pub frames: u32,
    /// Tiempo QPC en unidades de 100 ns, ausente ante un error de reloj.
    pub qpc: Option<u64>,
    /// Posición del primer cuadro en el dispositivo.
    pub position: u64,
    /// Windows informa de una discontinuidad.
    pub discontinuity: bool,
}

/// Captura de una entrada autorizada o de un árbol, sin mezcla global de respaldo.
pub struct Capture<'a> {
    _audio: &'a Audio,
    reader: IAudioCaptureClient,
    client: IAudioClient,
    event: Handle,
    process: Option<Handle>,
    _reservation: Option<tree::Root<'a>>,
}

impl<'a> Session<'a> {
    /// Inicia un cliente por eventos para el árbol de esta sesión.
    /// El llamador debe mostrar el indicador antes de iniciar la adquisición.
    pub fn capture_tree(&self) -> Result<Capture<'a>> {
        self.check()?;
        // SAFETY: duplicamos la vigilancia del PID sin acceso al contenido del proceso.
        let process = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, self.pid)? });
        self.process.ensure_alive()?;
        let root = self._audio.reserve(self.pid)?;
        let event = Handle::event()?;
        let client = activate(self.pid)?;
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
        // SAFETY: cliente de proceso recién activado, formato PCM fijo, evento válido
        // hasta después de soltar el cliente y los servicios en el mismo apartamento.
        let reader = unsafe {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, &PCM, None)?;
            client.SetEventHandle(event.0)?;
            let reader = client.GetService()?;
            self.check()?;
            client.Start()?;
            reader
        };
        Ok(Capture {
            _audio: self._audio,
            reader,
            client,
            event,
            process: Some(process),
            _reservation: Some(root),
        })
    }
}

impl Audio {
    /// Abre exclusivamente la entrada elegida. El llamador presenta el indicador
    /// de captura y obtiene consentimiento antes de invocar este método.
    pub fn microphone(&self, id: &str) -> Result<Capture<'_>> {
        let device = self.endpoint(id, Flow::Input)?;
        if !devices::is_microphone(&device)? {
            return Err(Error::new(
                E_INVALIDARG,
                "La entrada no está identificada como micrófono",
            ));
        }
        let event = Handle::event()?;
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_NOPERSIST;
        // SAFETY: endpoint de entrada comprobado, modo compartido sin LOOPBACK,
        // PCM estéreo fijo y handle válido hasta liberar los servicios WASAPI.
        let (client, reader) = unsafe {
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 400_000, 0, &PCM, None)?;
            client.SetEventHandle(event.0)?;
            let reader = client.GetService()?;
            client.Start()?;
            (client, reader)
        };
        Ok(Capture {
            _audio: self,
            reader,
            client,
            event,
            process: None,
            _reservation: None,
        })
    }
}

struct Release<'a>(&'a IAudioCaptureClient, u32);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        if self.1 != 0 {
            // SAFETY: pendiente solo si se salió anticipadamente del callback.
            unsafe {
                let _ = self.0.ReleaseBuffer(self.1);
            }
        }
    }
}

impl Capture<'_> {
    /// Espera datos o el cierre del proceso. No reserva memoria por paquete.
    /// El callback debe regresar pronto y no debe bloquear ni escribir archivos.
    pub fn read_for(
        streams: &mut [Self],
        duration: Duration,
        accept: impl FnMut(usize, Packet<'_>),
    ) -> Result<()> {
        Self::read_until_change(streams, duration, None, accept).map(|_| ())
    }

    /// Igual que read_for, pero retorna true si Windows notifica una nueva ruta.
    /// La señal de cambio tiene prioridad sobre la siguiente entrega de audio.
    pub fn read_until_change(
        streams: &mut [Self],
        duration: Duration,
        devices: Option<&DeviceEvents<'_>>,
        mut accept: impl FnMut(usize, Packet<'_>),
    ) -> Result<bool> {
        let n = streams.len();
        let offset = usize::from(devices.is_some());
        let count = offset + streams.iter().filter(|s| s.process.is_some()).count();
        if n == 0 || count + n > 64 {
            return Err(Error::from(E_INVALIDARG));
        }
        let mut handles = [HANDLE::default(); 64];
        if let Some(change) = devices {
            handles[0] = change.handle();
        }
        for (i, p) in streams
            .iter()
            .filter_map(|s| s.process.as_ref())
            .enumerate()
        {
            handles[offset + i] = p.0;
        }
        for (i, stream) in streams.iter().enumerate() {
            handles[count + i] = stream.event.0;
        }
        let start = Instant::now();
        while let Some(left) = duration.checked_sub(start.elapsed()) {
            let ms = left.as_millis().clamp(1, 1000) as u32;
            // SAFETY: hasta 64 handles válidos, propiedad de los clientes prestados.
            let i = match unsafe { WaitForMultipleObjects(&handles[..count + n], false, ms) } {
                WAIT_TIMEOUT => continue,
                WAIT_OBJECT_0 if offset == 1 => return Ok(true),
                WAIT_EVENT(i) if (i as usize) < count => {
                    return Err(Error::new(E_ABORT, "Finalizó la fuente"));
                }
                WAIT_EVENT(i) if (i as usize) < count + n => i as usize - count,
                _ => return Err(Error::from_thread()),
            };
            while start.elapsed() < duration && streams[i].packet(&mut |p| accept(i, p))? {}
        }
        streams
            .iter()
            .filter_map(|s| s.process.as_ref())
            .try_for_each(Handle::ensure_alive)?;
        Ok(false)
    }

    fn packet(&mut self, accept: &mut impl FnMut(Packet<'_>)) -> Result<bool> {
        let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
        let (mut position, mut qpc) = (0, 0);
        // SAFETY: el único lector opera en el hilo que obtuvo el servicio.
        // Las salidas están inicializadas y no comparten almacenamiento.
        unsafe {
            if self.reader.GetNextPacketSize()? == 0 {
                return Ok(false);
            }
            self.reader.GetBuffer(
                &mut data,
                &mut frames,
                &mut flags,
                Some(&mut position),
                Some(&mut qpc),
            )?;
        }
        if frames == 0 {
            return Ok(false);
        }
        let mut release = Release(&self.reader, frames);
        let samples = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
            None
        } else {
            if data.is_null() || !data.cast::<i16>().is_aligned() {
                return Err(Error::from(E_POINTER));
            }
            // SAFETY: WASAPI proporciona frames de 4 bytes contiguos en el PCM
            // negociado. El callback no puede retener la vista tras ReleaseBuffer.
            Some(unsafe { std::slice::from_raw_parts(data.cast::<[i16; 2]>(), frames as usize) })
        };
        accept(Packet {
            samples,
            frames,
            position,
            qpc: (flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0).then_some(qpc),
            discontinuity: flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0,
        });
        release.1 = 0;
        // SAFETY: se libera exactamente el tamaño leído, en el mismo hilo.
        unsafe {
            self.reader.ReleaseBuffer(frames)?;
        }
        Ok(true)
    }
}

impl Drop for Capture<'_> {
    fn drop(&mut self) {
        // SAFETY: el cliente está iniciado y el evento permanece vivo.
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
