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

/// Solo captura del proceso autorizado y sus descendientes. Sin captura global de respaldo.
pub struct Capture<'a> {
    _audio: &'a Audio,
    reader: IAudioCaptureClient,
    client: IAudioClient,
    event: Handle,
    process: Handle,
}

impl<'a> Session<'a> {
    /// Inicia un cliente por eventos para el árbol de esta sesión.
    /// El llamador debe mostrar el indicador antes de iniciar la adquisición.
    pub fn capture_tree(&self) -> Result<Capture<'a>> {
        self.check()?;
        // SAFETY: duplicamos la vigilancia del PID sin acceso al contenido del proceso.
        let process = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, self.pid)? });
        self.process.ensure_alive()?;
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
            process,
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
        mut accept: impl FnMut(usize, Packet<'_>),
    ) -> Result<()> {
        let n = streams.len();
        if !(1..=32).contains(&n) {
            return Err(Error::from(E_INVALIDARG));
        }
        let mut handles = [HANDLE::default(); 64];
        for (i, stream) in streams.iter().enumerate() {
            handles[i] = stream.process.0;
            handles[n + i] = stream.event.0;
        }
        let start = Instant::now();
        while let Some(left) = duration.checked_sub(start.elapsed()) {
            let ms = left.as_millis().clamp(1, 1000) as u32;
            // SAFETY: hasta 64 handles válidos, propiedad de los clientes prestados.
            let i = match unsafe { WaitForMultipleObjects(&handles[..2 * n], false, ms) } {
                WAIT_TIMEOUT => continue,
                WAIT_EVENT(i) if (i as usize) < n => {
                    return Err(Error::new(E_ABORT, "Finalizó la fuente"));
                }
                WAIT_EVENT(i) if (i as usize) < 2 * n => i as usize - n,
                _ => return Err(Error::from_thread()),
            };
            while start.elapsed() < duration && streams[i].packet(&mut |p| accept(i, p))? {}
        }
        streams.iter().try_for_each(|s| s.process.ensure_alive())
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
