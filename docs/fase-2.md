# Fase 2 · Aislamiento y controles de audio

La arquitectura de la v1 y el diseño visual están aprobados. Este primer hito consiste en dos utilidades locales de Rust para Windows 11 x64. No instala controladores, no activa el micrófono, no inyecta código y no mantiene un proceso al cerrar el ensayo.

**Consecuencia para el mezclador** · En la salida probada, la pista de una aplicación ya contiene el ajuste de escucha de Windows. Podemos reducir o silenciar la copia para grabar mientras se sigue oyendo la aplicación. No se puede reconstruir en esa copia una fuente que Windows ya ha silenciado. Indicar esta dependencia en la vista de Escucha. No compensar con ganancia ni abrir una captura global para suplir la pérdida.

## Prueba reproducible

Requisitos de [compilación local](../CONTRIBUTING.md), dispositivo predeterminado de reproducción y terminal de Windows. No se necesitan permisos de administrador. Desde la raíz del repositorio se puede compilar y verificar sin reproducir sonido.

```powershell
cargo build --release --workspace --locked
cargo test --workspace --locked
```

Para probar el dispositivo real, elegir un volumen de escucha cómodo. Los dos comandos siguientes **emiten tonos breves**.

```powershell
.\target\release\lumiq-audio.exe aislamiento
cargo test --release --locked -p lumiq-audio --test windows_audio -- --ignored --nocapture
```

El primer comando genera dos procesos independientes del mismo ejecutable con sesiones nuevas y sin persistencia de nivel. El segundo usa dos ejecutables distintos, un lote de reglas temporal y notificaciones de Windows. Ambos se limitan a procesos sintéticos que ellos mismos han lanzado. El comando de integración está excluido de la CI ordinaria porque el ejecutor puede carecer de una salida física.

### Procedimiento y criterios

1. Identificar exclusivamente las dos fuentes propias. A emite 500 Hz y B emite 1000 Hz. Se usan amplitudes de 256 sobre 32768 antes del mezclador, senoides estéreo, sesiones GUID distintas y salida multimedia predeterminada. El ensayo no cambia el volumen del dispositivo.
2. Abrir dos clientes mediante [ActivateAudioInterfaceAsync](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-activateaudiointerfaceasync) con [inclusión de cada árbol](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ns-audioclientactivationparams-audioclient_process_loopback_params). Esperar eventos y fin del proceso con una misma espera del sistema. Nunca sustituir un fallo por loopback de escritorio.
3. Tras cada cambio descartar 200 ms de estabilización. Recoger los primeros 24.000 cuadros de cada pista en hasta 640 ms. Son 500 ms a 48 kHz con dos muestras PCM de 16 bits por cuadro. Calcular RMS, pico y energía de cada tono en bloques de 20 ms por canal. Sumar potencias para evitar que se cancelen señales con fases opuestas. Los valores por debajo de −120 dBFS se muestran como −120.
4. Exigir ambas referencias iniciales por encima de −60 dBFS y una amplitud RMS del tono de al menos el 95 % del RMS total. En cada pista la amplitud del tono contrario debe quedar por debajo del 1 % de la referencia del emisor, equivalente a menos de −40 dB relativos. Exigir estabilidad de B y recuperación de A dentro de 1 dB. Son criterios de este ensayo, no una garantía para otras rutas.
5. Distinguir el silencio indicado por WASAPI de paquetes ausentes. Rechazar muestras incompletas, discontinuidades, relojes inválidos o saltos de QPC mayores que dos cuadros. El primer intento detectó una posición de dispositivo constante en cero en este loopback. Se usa el [tiempo QPC de GetBuffer](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiocaptureclient-getbuffer) en unidades de 100 ns. Las pruebas de regresión comprueban este caso y agujeros reales de tiempo.
6. Probar escucha de A al 100 %, 50 %, 0 %, silencio, recuperación y después silencio **solo en la pista**. Comprobar el nivel de las sesiones y la restauración final. El silencio digital se valida en memoria, sin generar un archivo. El programa devuelve error ante referencias insuficientes. Un ensayo inconcluso no prueba una fuga.

### Datos observados en Windows

Equipo y herramientas del [inventario de fase 1](pruebas.md). Windows 11 x64 26200.9168, salida multimedia predeterminada. No se verificó si el último tramo de esa salida era físico o virtual. Mediciones del 28 de diciembre de 2026 UTC. Compilación de publicación de [4720758](https://github.com/Alemsiano/Lumiq/commit/4720758).

**Cinco de cinco ensayos completos superados.** Se obtuvieron 60 ventanas válidas de 24.000 cuadros cada una. Ningún salto de QPC, bandera de discontinuidad ni error de reloj en esas ventanas. En cada pista, la frecuencia contraria quedó en el suelo de visualización del analizador. El ensayo verifica dos tonos sostenidos con este umbral, no ausencia absoluta de cualquier fuga en contenido arbitrario.

| Ajuste de A | A, RMS de entrada en dBFS | B, RMS de entrada en dBFS | Tono de A respecto al inicio |
|---|---:|---:|---:|
| 100 % | −58,6 | −58,7 | 0,0 dB |
| 50 % | −64,7 | −58,7 | −6,0 dB |
| 0 % | −96,7 | −58,7 | −64,4 dB |
| Silencio de Windows | −96,7 | −58,7 | −64,1 dB |
| Restauración | −58,6 | −58,7 | 0,0 dB |
| Silencio de la copia A | −58,6 | −58,7 | 0,0 dB antes del ajuste |

Las tres primeras diferencias del tono se calcularon antes del redondeo de presentación. Con el volumen de Windows al mínimo o en silencio quedó ruido residual de muy bajo nivel, sin el tono útil. El silencio aplicado solo en grabación sí produjo cero digital exacto a la salida del procesador de A. La pista B mantuvo señal y la lectura de los controles de Windows no cambió en ese paso. No se midió la presión sonora real de los auriculares.

La [prueba optativa de integración](../crates/audio/tests/windows_audio.rs) también pasó con dos ejecutables distintos. Detectó ambas altas por evento, comprobó aislamiento de pistas y rutas distintas, guardó una asignación en una carpeta temporal y silenció solo la sesión de Juego durante dos segundos desde otro proceso. Restauró los niveles y rechazó reabrir una fuente cerrada. Las 17 pruebas automáticas restantes se ejecutaron sin dispositivo. [CI de Windows del código medido](https://github.com/Alemsiano/Lumiq/actions/runs/52248174903).

Durante el desarrollo se corrigió un fallo de liberación en el límite COM. El parámetro de activación contiene un bloque de memoria prestado. Se impide que el destructor de PROPVARIANT intente liberarlo como memoria asignada por COM. Los ensayos completos anteriores se realizaron tras la corrección.

## Usar los controles de diagnóstico

```powershell
.\target\release\lumiq-audio.exe sesiones
.\target\release\lumiq-engine.exe observar 60
```

El primer comando enumera sesiones activas de salidas de reproducción. El segundo escucha notificaciones durante un minuto y solo muestra recuentos, sin captura. Se descartan las sesiones sin identidad inequívoca, las de sistema sin PID y las inaccesibles. [GetProcessId puede devolver una sesión compartida aunque la llamada tenga éxito](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessioncontrol2-getprocessid). Por eso la capa FFI comprueba el código de resultado exacto.

Para los comandos siguientes sustituye **ID** por el identificador temporal completo que muestra la lista. Contiene el PID y la fecha de creación del proceso. No publiques el listado, puede contener información privada.

| Comando de lumiq-audio | Efecto |
|---|---|
| `asignar ID juego` | Recuerda la ruta exacta del ejecutable. Canales disponibles para reproducción, juego, chat, multimedia y auxiliar. El micrófono será una entrada separada |
| `asignar ID quitar` | Retira la asignación. Una asignación nunca autoriza capturar |
| `ajustar ID 50 10` | Durante diez segundos reduce a la mitad la escucha de las sesiones de ese proceso |
| `ajustar juego silencio 10` | Silencia temporalmente las sesiones asignadas a Juego, incluidas las nuevas que se detecten durante ese intervalo |
| `medir ID 5` | Captura cinco segundos del árbol elegido, incluidos sus hijos. Muestra RMS y pico sin guardar muestras. Requiere terminal visible |

Usar solo con fuentes autorizadas. Una aplicación multiproceso puede incluir pestañas o procesos secundarios. La prueba solo ofrece una selección manual de árbol a la vez. No abrir varias capturas de árboles superpuestos. La señal y los avisos aparecen en la consola durante este diagnóstico. Falta la ventana indicadora independiente para la versión de uso diario.

Las reglas se guardan en `%LOCALAPPDATA%\Lumiq\canales.tsv`. Dos escritores no pueden modificar a la vez este archivo. Los cambios de escucha duran de 1 a 60 segundos. Se respetan silencios previos y el volumen relativo inicial. Ctrl+C permite restaurar en la utilidad de ajuste. Al terminar, se revierte cada campo que conserve su valor temporal. Una terminación forzada o un fallo del servicio de audio pueden impedir la restauración. Revisar entonces el mezclador de Windows. No hay recuperación automática tras cierre abrupto todavía.

La observación registra [sesiones nuevas](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessionmanager2-registersessionnotification), [eventos de sesión](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nn-audiopolicy-iaudiosessionevents) y [cambios de dispositivo](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-immdeviceenumerator-registerendpointnotificationcallback). Los callbacks envían un aviso acotado al hilo MTA. Las interfaces COM se administran en el hilo propietario. La herramienta de diagnóstico no requiere productos de mezcla externos.

## Rendimiento

### Observador sin captura

El motor de diagnóstico de [b3427be](https://github.com/Alemsiano/Lumiq/commit/b3427be) se inició con `lumiq-engine.exe observar 620` en modo de publicación, sin interfaz ni captura. Tras 10 segundos de estabilización se tomaron 600 muestras a intervalos de un segundo. Se registró una sesión activa al inicio y cero avisos de cambio. Este binario se midió antes de los últimos cambios a la utilidad de consola. La ruta de observación no cambió después.

| Métrica del proceso | Media | Máximo |
|---|---:|---:|
| Memoria residente total (WorkingSet64) | 12,08 MB | 12,16 MB |
| Memoria privada comprometida (PrivateMemorySize64) | 1,99 MB | 2,10 MB |

El incremento observado de TotalProcessorTime fue de 0 s en 600,01 s de pared. El cálculo normalizado por los 20 procesadores lógicos da 0,00 % con la resolución del contador. No implica consumo literalmente nulo. Esta ejecución quedó por debajo de 1 % de CPU y 50 MB en reposo. Es una medición del observador, no del motor completo. Falta repetir con distintas cargas de sesiones y con el resto de servicios habilitados.

### Ensayo de aislamiento activo

Valores orientativos del proceso analizador en las cuatro repeticiones instrumentadas, con lecturas cada 100 ms hasta la última muestra previa al cierre. Se incluye la detección espectral. Se excluyen los dos emisores sintéticos, el sistema de audio de Windows y el observador externo. Ventanas cortas y resolución de contador limitada. No usar estos datos como coste total de grabación.

| Repetición | Duración | CPU normalizada aproximada | Máximo residente | Máximo privado comprometido |
|---|---:|---:|---:|---:|
| 2 | 5,17 s | 0,076 % | 13,14 MB | 4,49 MB |
| 3 | 5,17 s | 0,060 % | 13,12 MB | 4,49 MB |
| 4 | 5,17 s | 0,015 % | 13,15 MB | 4,48 MB |
| 5 | 5,16 s | 0,045 % | 13,14 MB | 4,47 MB |

El ensayo completo no mantiene un archivo de muestras ni una cola de paquetes. Al finalizar, no quedaron procesos de diagnóstico activos.

## Licencias y coste

Se emplean [windows-rs](https://github.com/microsoft/windows-rs) y windows-core 0.62.2, fijados en el lockfile. De las 15 dependencias externas detectadas, 14 declaran MIT o Apache-2.0. La dependencia de compilación unicode-ident 1.0.27 exige además Unicode-3.0. Se conserva su [aviso íntegro](../LICENSE-UNICODE) y la excepción de cargo-deny se restringe a esa versión. El cambio no autoriza otras licencias ni gastos.

La v1 será gratuita para el proyecto. Sin certificado comercial de Windows y sin controlador propio. Mantener [metadatos de actualización firmados con claves propias](arquitectura.md#privacidad-y-publicación) y las sumas del instalador para la fase 6. No se ha comprado, inscrito ni publicado ningún certificado.

## Qué queda por validar

- Repetir en salida física identificada, HDMI, Bluetooth y dispositivos virtuales. No extrapolar a todos los juegos ni a software que use modo exclusivo.
- Probar sesiones multiproceso, altas durante un silencio, cambio de salida, desconexiones, reanudación y fin inesperado. Verificar que no se capture otra fuente y que se recuperen los niveles.
- Evaluar deriva de reloj bajo carga y en sesiones largas, medición con varios canales, entrada de micrófono con permiso y exclusión de árboles solapados.
- Ensayar la separación deseada de escucha y grabación en las rutas compatibles. La entrega no promete escucha silenciada con grabación intacta. No se ha alterado el alcance de v1 para ocultar esta limitación.
- Repetir las pruebas de recursos con el motor final y medir el impacto en un juego. No se han implementado ni medido vídeo, interfaz, DSP completo ni distribución.
