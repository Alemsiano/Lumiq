# Arquitectura propuesta para Lumiq

**Arquitectura de la v1 aprobada.** Priorizar el rendimiento durante el juego y mantener el proyecto personal sin costes obligatorios. El primer ensayo de audio está en la [fase 2](fase-2.md). Las rutas de vídeo y de interfaz siguen pendientes de implementación.

## Procesos y límites

```text
Sesión interactiva del usuario de Windows
┌────────────────────┐   órdenes y estado   ┌──────────────────────────────┐
│ Interfaz efímera   │◄── tubería local ───►│ Motor residente por usuario │
│ edición y galería  │                      │ atajos e indicador visible  │
└────────────────────┘                      └─────────┬───────────┬───────┘
                                         eventos WASAPI          WGC
                                         5 buses de audio         ↓
                                               ↓            D3D11 → MFT
                                         DSP → AAC               ↓
                                               └──► paquetes ◄───┘
                                                        ↓
                                         anillo RAM o segmentos en disco
                                               ↙                 ↘
                                     clip retrospectivo     sesión completa
                                               ↘                 ↙
                                        archivo local y catálogo
```

El servicio lógico será un **proceso normal por sesión interactiva**. [Los servicios de Windows se ejecutan en la sesión 0](https://learn.microsoft.com/en-us/windows/win32/services/interactive-services). Separar la interfaz y el motor con los permisos del mismo usuario permite al motor gestionar teclas, dispositivos, el indicador de captura y el aviso incluso cuando el usuario cierra la ventana. Evita un servicio privilegiado que deba comunicarse con varios escritorios. Al bloquear el escritorio o cambiar de usuario se detendrá la adquisición y se cerrará el segmento abierto. Reanudar exigirá comprobar la selección de origen.

Cerrar la ventana terminará el proceso gráfico, liberará texturas y cancelará suscripciones. Una opción separada detendrá el motor. Mantener una grabación al cerrar requiere un indicador propio mientras dure, un comando para detenerla y una advertencia en el primer uso. Ninguna captura automática al instalar. Sin sondeo continuo, inyección, DLL en juegos, lectura de memoria del juego, superposiciones enganchadas ni telemetría.

| Crate reservado | Responsabilidad futura | Límite |
|---|---|---|
| `engine` | Ciclo de vida, políticas, perfiles, teclas globales, reloj común e indicador | Sin dependencias del framework de la interfaz |
| `audio` | Core Audio, sesiones, entradas y capturas de proceso | Objetos COM en el hilo y apartamento apropiados |
| `dsp` | Mezcla, remuestreo, ecualización y dinámica | Rust seguro, bloques preasignados, sin acceso a disco |
| `capture` | Selección consentida, WGC y posible DXGI | Entrega superficies GPU con tiempo y adaptador |
| `encode` | Capacidades, MFT o SDK, paquetes y repetición | No administra vistas ni catálogo |
| `library` | Contenedor, índice local reconstruible, miniaturas, recorte y exportación | Trabajo de fondo limitado durante juego |
| `ipc` | Protocolo versionado y transporte | Sin referencias COM, punteros o tramas crudas |
| `ui` | Ventanas, accesibilidad, paleta, asistentes y edición | Proceso que puede desaparecer entre órdenes |
| `updater` | Comprobar versión, firma, consentimiento y reversión | Ejecución puntual fuera de la captura |

Se han reservado nueve miembros. Audio y motor incorporan las primeras utilidades de diagnóstico de la fase 2. Cada dependencia requiere una validación de licencia y coste.

## Comunicación y fallos

- Tubería con nombre por sesión y SID de inicio de sesión. [DACL explícita con derechos mínimos](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights), rechazo de clientes remotos, exclusión de un segundo servidor y validación del interlocutor. La ACL predeterminada sería demasiado amplia. Otro proceso malicioso del mismo usuario sigue siendo un riesgo.
- Negociar versión y capacidades, enviar instantánea inicial y cambios numerados. Propuesta de límite de 64 KiB por mensaje con validación previa a la reserva. Identificadores de orden para hacer idempotente el guardado tras reconexión. Jamás aceptar líneas de comandos o rutas arbitrarias para ejecutar.
- Coalescer cambios rápidos del fader. Medidores de pico con actualización al suscribirse y entrega del último valor, sin cola histórica. No enviar medidores a la interfaz cerrada. Los archivos son la vía para previsualizar clips ya guardados.
- Sin E/S bloqueante, asignaciones por muestra ni esperas por el editor en hilos críticos. Reservas limitadas y reloj monotónico común. Descartar primero trabajo de vista previa y miniaturas. Contabilizar retrasos, cuadros perdidos y discontinuidades sin almacenar contenido.
- Limitar toda llamada FFI a módulos de borde. Empezar con [windows-rs](https://learn.microsoft.com/en-us/windows/dev-environment/rust/rust-for-windows) y solo las familias de API necesarias. Cada excepción al lint de código inseguro debe justificar punteros, tamaños, vida útil, propiedad COM, sincronización y orden de cierre. No se ha incluido ninguna excepción.

## Vídeo y GPU

1. Usar [Windows.Graphics.Capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) con comprobación de soporte y elección de ventana o monitor. Mantener el borde del sistema cuando corresponda y añadir indicador visible propio. Una ventana cerrada, protegida o inaccesible detiene esa fuente. Nunca sustituirla por el escritorio sin permiso.
2. Evaluar [CreateFreeThreaded](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.direct3d11captureframepool.createfreethreaded) con un conjunto pequeño de superficies D3D11. Registrar tiempo de captura, tamaño útil y cambios de formato. Rehacer el conjunto al redimensionar con sincronización de recursos. Evaluar [Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) por salida solo para **monitor autorizado** si aporta compatibilidad o rendimiento medible. Contemplar pérdida de acceso, rotación y cambio de pantalla.
3. Seleccionar el mismo adaptador por LUID para capturar, escalar, convertir color y codificar. Probar procesador de vídeo D3D11 a NV12 para SDR o P010 si la ruta de 10 bits lo admite. Validar color HDR antes de ofrecerlo. Se admiten operaciones GPU a GPU. Una descarga de píxeles a RAM en el camino de grabación incumple la meta. Solo los paquetes comprimidos salen hacia el contenedor.
4. Enumerar [MFT de hardware](https://learn.microsoft.com/en-us/windows/win32/api/mfapi/nf-mfapi-mftenumex) y verificar [compatibilidad D3D11](https://learn.microsoft.com/en-us/windows/win32/medfound/mf-sa-d3d11-aware), [gestor DXGI](https://learn.microsoft.com/en-us/windows/win32/api/mfobjects/nn-mfobjects-imfdxgidevicemanager) y [entrada como superficie](https://learn.microsoft.com/en-us/windows/win32/api/mfapi/nf-mfapi-mfcreatedxgisurfacebuffer). Validar inicialización y codificar una muestra para cada configuración. Enumerar un transformador o detectar la marca de GPU es insuficiente.
5. Evaluar [NVENC](https://developer.nvidia.com/video-codec-sdk) de NVIDIA, [AMF](https://github.com/GPUOpen-LibrariesAndSDKs/AMF) de AMD y [oneVPL](https://intel.github.io/libvpl/latest/API_ref/VPL_structs_memory.html) de Intel donde el MFT falle o consuma más. Comparar sobre el mismo equipo, con igual calidad útil y formato. Usar FFI desde Rust a componentes autorizados. Verificar versiones, licencias y redistribución antes de integrar cada SDK.
6. Ofrecer 720p a 2160p, 30/60/120/144 FPS, bitrate, H.264, HEVC y AV1 según pruebas de cada combinación. Mostrar las incompatibilidades y proponer una modalidad compatible. No cambiar silenciosamente a CPU o a otro monitor. Si el juego o la pantalla entregan menos cuadros, declarar la cadencia real. En equipos híbridos medir tráfico entre adaptadores.

## Paquetes, audio y persistencia

- Una sola codificación cuando repetición y sesión compartan formato. Anillo de paquetes con marcas PTS, DTS, duración, parámetros de flujo y puntos de acceso aleatorio. Reservar el grupo de imágenes previo al límite temporal para poder decodificar el comienzo. Cortar por un punto seguro, por ejemplo IDR en H.264 con GOP cerrado. Mantener la configuración del decodificador y el desfase de audio. Informar de la duración efectiva.
- En el atajo, fijar una instantánea de referencias, escribir fuera del hilo crítico y limitar guardados simultáneos. El escritor de sesión consume el mismo flujo desde su inicio y no retiene toda la sesión en RAM. Rechazar o detener con aviso si el almacenamiento se satura, evitando una cola sin límite.
- Alternativa en disco con segmentos circulares, cuota, espacio mínimo, indicador y caducidad. Archivos parciales privados por usuario, recuperación tras caída y finalización con cambio de nombre en el mismo volumen. Explicar las escrituras y el posible contenido residual en el SSD.
- Evaluar Matroska para el original con cinco pistas etiquetadas y temporizadas. Contrastar [mkwriter](https://docs.rs/crate/mkwriter/latest) y [oxideav-mkv](https://docs.rs/oxideav-mkv/latest/oxideav_mkv/) con los [identificadores de códec](https://www.matroska.org/technical/codec_specs.html). Probar [AAC de Media Foundation](https://learn.microsoft.com/en-us/windows/win32/medfound/aac-encoder) por canal, silencio explícito ante ausencia y conservación de la sincronía. Muchos reproductores seleccionan una sola pista. Ofrecer exportar una mezcla estéreo para compartir. Evaluar [MP4 de Windows](https://learn.microsoft.com/en-us/windows/win32/medfound/mpeg-4-file-sink) para ese caso. La conformidad de códecs, tiempo de inicio, búsqueda y reproducción se verifica antes de adoptar una biblioteca.
- El editor elegirá remultiplexar para cortes compatibles sin alterar los paquetes de vídeo. Para corte exacto entre puntos seguros, explicar el ajuste temporal o la necesidad de recodificar. Cambiar volumen obliga normalmente a procesar el audio afectado. Si hay límite de bytes, descontar audio y margen de contenedor antes de estimar el bitrate. Comprobar tamaño final, reintentar con menos bitrate o indicar que el límite es inviable. Nunca sobrescribir el original.

## Privacidad y publicación

Configuración y catálogo por usuario. El nombre del juego, asignaciones, clips y diagnósticos se quedan en el equipo. Sin red en captura. La comprobación de versiones será una excepción explícita y desactivable, con petición mínima a GitHub, sin identificadores del equipo. Explicar que el servidor recibe los datos normales de una conexión.

En fase 6, validar las etiquetas estables `vX.Y.Z`, compilar desde el lockfile y repetir pruebas, auditorías, comprobación de tamaño, licencias y secretos. Distribuir por [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) un instalador Win32, sumas SHA-256 y metadatos de versión firmados con claves propias. Separar permisos de lectura, firma y publicación. No se requiere un certificado Authenticode comercial para la distribución directa prevista. [Windows puede mostrar una advertencia de SmartScreen o bloquear un ejecutable sin firma de editor](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options). Comunicarlo sin sugerir deshabilitar protecciones. La política de controladores de kernel es independiente.

**Verificación de actualizaciones sin pagos.** Evaluar una implementación mantenida de [The Update Framework](https://theupdateframework.github.io/specification/latest/) en Rust. Incluir raíz pública de confianza en la aplicación y conservar las claves privadas fuera del repositorio. Comprobar firmas de metadatos, expiración, versión, plataforma, longitud y hash del instalador antes de pedir permiso. Rechazar metadatos caducados o alterados y retrocesos no solicitados. Separar el primer canal de confianza de la suma publicada junto al instalador. Una firma del proyecto no crea reputación SmartScreen. Esperar al fin de la captura, conservar la versión anterior verificada y una copia de la configuración, y probar la reversión. No se ha generado ninguna clave ni implementado el actualizador en esta fase.

Habilitar el flujo de publicación tras probar la instalación y la verificación de actualizaciones. La [validación en Windows](../.github/workflows/windows.yml) funciona por separado. Sin etiquetas ni distribución de binarios durante estos ensayos.
