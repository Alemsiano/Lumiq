# Fase 2 · Validación de audio en Windows 11

**Audio básico implementado.** Se validaron el aislamiento, los controles de sesión, la captura de micrófono, las reglas por aplicación y el cambio entre flujos ya disponibles. Queda por observar una conexión y retirada física con captura activa. La prueba se limita a las utilidades de consola de la v1. Presupuesto utilizado de 0 USD, sin controlador propio ni dependencias nuevas.

Mediciones del 28 de diciembre de 2026 UTC. [Equipo de prueba](pruebas.md) con Windows 11 x64 26200.9168, i7-13700H, 20 procesadores lógicos y 24 GiB de RAM. Compilación de publicación de [154b0ae](https://github.com/Alemsiano/Lumiq/commit/154b0ae) y última comprobación de entrada con [a1e904e](https://github.com/Alemsiano/Lumiq/commit/a1e904e). Ver también [procedimiento inicial, controles y resultados de aislamiento](fase-2.md).

## Micrófono y cambio automático

Se encontraron dos entradas clasificadas como micrófono y catorce salidas activas, incluidas virtuales. Se aceptan entradas identificadas como micrófono o auriculares con micrófono por [la propiedad de forma física](https://learn.microsoft.com/en-us/windows/win32/coreaudio/pkey-audioendpoint-formfactor). Se comprueban dirección, estado e identidad antes de abrir. Un dispositivo que declare otra categoría no se selecciona como micrófono.

| Tramo de entrada | Cuadros a 48 kHz | RMS | Pico | Tiempo QPC cubierto |
|---|---:|---:|---:|---:|
| A · Micrófono físico | 76.800 | −23,4 dBFS | −8,3 dBFS | 1.599 ms |
| B · Entrada virtual predeterminada | 76.320 | −96,7 dBFS | −90,3 dBFS | 1.590 ms |
| A · Micrófono físico reabierto | 76.800 | −27,9 dBFS | −15,0 dBFS | 1.599 ms |

La entrada física produjo señal. La virtual entregó cuadros casi en silencio. No se ha confirmado voz inteligible, calidad subjetiva ni su causa. Cada primera entrega señaló discontinuidad de arranque. Se contaron cero avisos de discontinuidad posteriores y cero marcas de tiempo inválidas. Los tramos se midieron por separado. La tabla no mide la latencia entre dispositivos. El comando no guarda muestras.

En reproducción se probaron la salida virtual predeterminada, los altavoces físicos y el retorno a la primera. Se entregaron 21.607, 22.080 y 22.087 cuadros de [silencio WASAPI](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiorenderclient-releasebuffer) tras el llenado inicial. Esto verifica que cada cliente acepta datos. La prueba de niveles posterior sí usó tonos.

**Alcance del ensayo A → B → A.** Se simula la disponibilidad de los dos dispositivos y se abren clientes WASAPI reales de forma consecutiva. Se rechazaron identificadores de direcciones cruzadas. En una prueba separada se llamaron los callbacks COM de alta, estado, retirada y cambio de predeterminado con eventos simulados. Se verificó el despertar, la agrupación de notificaciones y el filtrado de roles. Durante 420 segundos de vigilancia pasiva no se recibió una conexión o retirada real. No se desconectó ningún dispositivo por software ni se modificaron las preferencias de Windows.

El flujo de diagnóstico sigue [avisos de Windows](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-immdeviceenumerator-registerendpointnotificationcallback). Una señal despierta la espera de audio y el hilo propietario vuelve a enumerar las rutas. Si cambia la selección, se suelta el cliente previo antes de abrir el siguiente. Se limitan los reintentos ante [invalidación de dispositivo](https://learn.microsoft.com/en-us/windows/win32/coreaudio/recovering-from-an-invalid-device-error). La selección rige solo los flujos propios de Lumiq. El observador del motor sigue la salida sin reproducir ni adquirir audio.

| Opción | Comportamiento |
|---|---|
| `sistema` | Sigue el predeterminado multimedia de Windows. Espera si no existe uno apto |
| `nuevo` | Parte del predeterminado y adopta una única alta activa apta. Al retirarla vuelve al predeterminado disponible. Si llegan varias juntas, conserva una ruta válida o sigue el cambio de predeterminado. No elige por posición |
| ID del dispositivo | Mantiene una ruta fija. Si desaparece durante la prueba, espera su regreso sin cambiar a otro micrófono |

## Sesiones multiproceso

Se distinguieron tres casos mediante procesos de prueba propios. Se usó el [loopback por árbol documentado](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/), sin inspeccionar memoria ni inyectar código.

1. Dos ejecutables en sesiones separadas mantuvieron sus frecuencias aisladas. Un segundo proceso del ejecutable asignado a Juego se abrió durante el silencio del grupo. Recibió el ajuste por notificación, el control externo al grupo quedó intacto y se restauraron los niveles. El tiempo de reacción no garantiza silencio desde el primer cuadro.
2. Un hijo que empezó después de abrir la captura apareció dentro del árbol del padre. Se rechazaron las reservas duplicadas y la superposición padre e hijo en ambos órdenes. Tras cerrar el hijo terminó su captura y se pudo volver a abrir la del padre.
3. Dos procesos abrieron una misma sesión de Windows con un GUID de prueba compartido. [GetProcessId](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessioncontrol2-getprocessid) devolvió `AUDCLNT_S_NO_SINGLE_PROCESS`, código `0x0889000D`. Lumiq excluyó la sesión en vez de atribuirla al primer PID.

| Captura | 500 Hz del padre | 1.000 Hz del hijo |
|---|---:|---:|
| Padre antes de crear el hijo | −58,6 dBFS | ≤ −120 dBFS |
| Padre después del alta | −58,6 dBFS | −58,7 dBFS |
| Solo hijo | ≤ −120 dBFS | −58,7 dBFS |
| Padre tras el cierre del hijo | −58,6 dBFS | ≤ −120 dBFS |

Cada ventana contiene 24.000 cuadros, sin saltos detectados ni marcas inválidas. −120 dBFS es el suelo de presentación. La protección contra solapamientos se aplica por instancia de `Audio`. Usa una [instantánea de procesos](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/nf-tlhelp32-createtoolhelp32snapshot) al añadir una segunda raíz, sin explorar el sistema por paquete. Un ancestro intermedio ya cerrado puede faltar en la instantánea. No coordina dos consolas independientes ni separa pestañas mezcladas dentro del mismo árbol.

## Dos mezclas sin controlador ni coste

La [API de activación](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-audioclient_activation_type) y los [modos de captura por proceso](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-process_loopback_mode) permiten incluir o excluir un árbol. No documentan un selector universal para tomar su señal antes del volumen de sesión. Las opciones de referencia anteriores o posteriores al volumen para [objetos de procesamiento de audio y cancelación de eco](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/windows-11-apis-for-audio-processing-objects) tienen otro alcance.

En el ensayo `windows_mix_limits` una sesión sintética de 500 Hz varió su nivel de Windows. Valores relativos al tono inicial de cada salida, tras 200 ms de estabilización. Se procesaron además dos ramas del mismo paquete en memoria, una silenciada y otra a ganancia unitaria. No se reprodujo una segunda copia.

| Escucha en Windows | Salida virtual | Salida física |
|---|---:|---:|
| 100 % | 0,00 dB | 0,00 dB |
| 50 % | −6,02 dB | −6,02 dB |
| 25 % | −12,04 dB | −12,04 dB |
| 0 % | −64,08 dB | −77,57 dB |
| Silencio | −64,10 dB | −77,71 dB |
| Restauración | 0,00 dB | 0,00 dB |

Al silenciar en Windows quedó como máximo una unidad PCM de 16 bits de ruido residual. Al silenciar solo una rama en Rust, esta dio cero digital y la otra conservó señal cuando la sesión la entregó.

**Decisión para v1.** Usar escucha directa y una sola captura por árbol autorizado. La pista puede atenuarse o silenciarse sin afectar a la escucha. Si se silencia una sesión de Windows también se pierde el contenido útil de la pista en las dos salidas medidas. El mezclador debe advertirlo. No duplicar la reproducción ni aumentar la ganancia automáticamente.

| Alternativa gratuita | Qué permite y qué falta |
|---|---|
| Micrófono o PCM que entrega voluntariamente una aplicación | Dividir antes de los faders permite dos ganancias independientes. La separación digital se probó en memoria. No se ha construido la monitorización de micrófono en altavoces, con riesgo de realimentación |
| Compensar la atenuación conocida | Multiplicar la amplitud medida por 2 o 4 recuperó la referencia al redondear a 0,01 dB al 50 % y 25 %. Es una estimación sobre un tono estable. No recupera fidelidad, amplifica ruido, falla al variar el control y es indefinida en silencio. Descartada como solución general |
| Segunda salida ya disponible y físicamente inaudible | El usuario podría [enviar una aplicación a otra salida](https://support.microsoft.com/en-us/windows/hardware/audio/fix-app-audio-not-working-while-system-sounds-work-in-windows) con la sesión al 100 %. Lumiq capturaría esa fuente, enviaría su propia escucha a los auriculares y conservaría la pista. Requiere que el original no se oiga y que la aplicación respete la ruta. Añade reproducción, sincronización y latencia. No se ha validado el circuito completo ni habilitado por defecto |

El segundo dispositivo debe existir previamente para mantener el coste cero. No se instala software de terceros, no se modifica la salida global ni se recurre a interfaces privadas. Para una aplicación arbitraria que suena directamente en los mismos auriculares no se ha encontrado una vía documentada que asegure la independencia total.

## Rendimiento del observador

Se midió `lumiq-engine observar 610` en modo de publicación de [e39d7b5](https://github.com/Alemsiano/Lumiq/commit/e39d7b5). Las 600 muestras del proceso se tomaron a intervalos de un segundo desde el arranque. Se realizaron pruebas de sesiones y de dispositivos en procesos separados. El observador registró 91 actualizaciones al terminar. Las notificaciones de volumen despiertan el observador sin reconstruir todas las suscripciones. No se midió por separado el beneficio de esa optimización.

| Métrica | Media | Máximo muestreado |
|---|---:|---:|
| Memoria residente total | 12,67 MB | 13,13 MB |
| Memoria privada comprometida | 2,22 MB | 2,71 MB |
| CPU del proceso normalizada por 20 hilos lógicos | 0,0034 % | Sin medir |

Se contabilizaron 0,40625 segundos de CPU en 600,008 segundos de pared. Se usan MB decimales. La medición incluye el inicio y los cambios de sesiones, excluye la carga de los emisores, los clientes de captura, el sistema de audio y la adquisición de vídeo. El observador quedó por debajo del objetivo de 1 % de CPU y 50 MB. La [prueba previa de reposo](fase-2.md#observador-sin-captura) registró un máximo residente de 12,16 MB. Repetir al integrar el motor completo. Estas medidas no prueban latencia de monitorización ni impacto en FPS.

## Reproducción y comprobaciones manuales

Usar una terminal local visible. No publicar los identificadores ni los nombres del inventario. Las 26 pruebas normales no requieren dispositivos. Las cuatro pruebas optativas usan fuentes propias, tres de ellas emiten tonos suaves. Elegir un volumen cómodo antes de comenzar.

```powershell
cargo build --release --workspace --locked
cargo test --workspace --locked
cargo test --release --locked -p lumiq-audio --lib -- --ignored --nocapture --test-threads=1
cargo test --release --locked -p lumiq-audio --test windows_audio -- --ignored --nocapture --test-threads=1
$audio = '.\target\release\lumiq-audio.exe'
& $audio aislamiento
& $audio dispositivos
& $audio vigilar 60
```

Para medir la segunda salida en una terminal nueva, tras consultar `dispositivos`, ejecutar lo siguiente. El ID elegido solo se usa en la prueba de niveles.

```powershell
$env:LUMIQ_TEST_OUTPUT = Read-Host 'ID de la salida para el tono de prueba'
cargo test --release --locked -p lumiq-audio --test windows_audio windows_mix_limits -- --ignored --nocapture
```

Desde la terminal con `$audio` definido, ejecutar cada comando por separado. `microfono` y `conmutar` con dos entradas **abren los micrófonos seleccionados**. La consola muestra el indicador de captura. La herramienta rechaza una redirección del indicador fuera de la terminal.

```powershell
& $audio microfono sistema 5
& $audio microfono nuevo 30
& $audio salida nuevo 30
& $audio conmutar (Read-Host 'ID A') (Read-Host 'ID B de la misma dirección')
```

Para comprobar la conexión física pendiente, seguir esta secuencia.

1. Con `vigilar 60`, conectar un dispositivo USB de audio, esperar cinco segundos y retirarlo. Deben cambiar los recuentos y la selección de la dirección correspondiente. La vigilancia no captura.
2. Repetir durante `microfono nuevo 30` con un micrófono USB y una señal breve antes, durante y después. Esperar tramos separados, señal en el micrófono elegido y regreso al predeterminado. Si no existe otro válido, comprobar que queda en pausa. Repetir con el ID fijo y verificar que no abre otro micrófono.
3. Repetir con `salida nuevo 30` y auriculares. Confirmar que se entregan cuadros de silencio en cada tramo. Comprobar por separado `sistema` si Windows cambia el predeterminado.
4. Si hay varias entradas virtuales, elegir el ID del micrófono físico y verificar niveles antes de atribuir el silencio al capturador. En el equipo de ensayo la predeterminada virtual quedó cerca del silencio en todas las repeticiones.

Quedan fuera de las mediciones realizadas las desconexiones físicas, suspensión y reanudación, modos exclusivos, perfiles Bluetooth, navegadores o juegos concretos, la deriva de sesiones largas y las pruebas de vídeo y DSP de fases posteriores.
