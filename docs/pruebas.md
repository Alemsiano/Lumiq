# Entorno, mediciones y plan de pruebas

## Verificación de fase 1

Inventario obtenido localmente el 28 de diciembre de 2026 UTC. Se omiten nombre del equipo, rutas, identificadores físicos, datos de perfil y contenido audiovisual.

| Elemento | Observación |
|---|---|
| Windows | Windows 11 IoT Enterprise LTSC x64 según CIM, DisplayVersion 25H2, compilación 26200.9168 según registro. Es una combinación de etiquetas reportada por este equipo |
| CPU y RAM | Intel Core i7-13700H, 14 núcleos, 20 procesadores lógicos, 24 GiB instalados |
| GPU visible | NVIDIA GeForce RTX 4060 Laptop GPU. Controlador 621.47, 8188 MiB de VRAM declarados por nvidia-smi |
| Modo de pantalla | 1920 × 1080 a 144 Hz. No demuestra captura 4K ni 144 FPS sostenidos |
| Audio | Servicios Windows Audio y Audio Endpoint Builder en ejecución. Dispositivos físicos y virtuales presentes. No se accedió a las muestras |
| Compilación | rustc y Cargo 1.100.1 local, destino x86_64-pc-windows-msvc. Visual Studio Build Tools 2022, MSVC 14.44.35207 y SDK 10.0.26100.0 |
| Repositorio | Git 2.55.0.windows.3, GitHub CLI 2.106.1 con sesión activa. Cargo-deny 0.22.3 y Gitleaks 8.30.1 obtenidos como herramientas locales de trabajo con SHA-256 comprobado |
| Ejecutor de CI | [Windows x64 en GitHub Actions](https://github.com/Alemsiano/Lumiq/actions/runs/52212216796), etiqueta windows-2025, rustc 1.101.0 registrado en esa ejecución |

### Resultado reproducible

Seguir la [guía de contribución](../CONTRIBUTING.md). Verificar en la pestaña [Actions](https://github.com/Alemsiano/Lumiq/actions) que el flujo corresponde al mismo commit consultado.

| Control | Resultado observado |
|---|---|
| Cargo metadata y lockfile | 9 miembros propios con licencia dual, 0 dependencias externas de producto |
| Formato, compilación, Clippy y documentación | Correctos en el entorno local y en el primer flujo de Windows |
| Cargo test | Se enlazaron y ejecutaron los arneses. 0 pruebas funcionales, 0 fallos |
| Cargo-deny | Avisos, restricciones, licencias y fuentes sin infracciones. Deberá repetirse al añadir cada dependencia |
| Revisión visual | Siete maquetas y [nueve muestras de contraste](diseno/README.md#contraste-y-accesibilidad). No hay interfaz compilada |
| Audio, captura, juego y rendimiento | Sin ejecutar. No hay funcionalidades en esta fase |

Para actualizar el inventario local, se pueden consultar los campos del sistema con PowerShell. Revisar cualquier salida antes de compartirla.

```powershell
Get-CimInstance Win32_OperatingSystem | Select-Object Caption, OSArchitecture, Version, BuildNumber
Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, CurrentHorizontalResolution, CurrentVerticalResolution, CurrentRefreshRate
Get-Service Audiosrv, AudioEndpointBuilder
rustup show active-toolchain
rustc -Vv
cargo -V
gh --version
```

## Estimación del búfer

**MB decimales de carga útil = (Mbps de vídeo + suma de Mbps de audio) × segundos ÷ 8.** Para cinco pistas a 128 kbps cada una, el audio suma 0,640 Mbps. Los valores son cálculos de dimensionamiento, independientes de la medición del motor.

| Duración | Vídeo a 20 Mbps | Cinco pistas | Carga útil total |
|---|---:|---:|---:|
| 15 s | 37,5 MB | 1,2 MB | 38,7 MB |
| 60 s | 150 MB | 4,8 MB | 154,8 MB |
| 10 min | 1500 MB | 48 MB | 1548 MB |

A 20,64 Mbps, un flujo circular continuo equivale aproximadamente a 9,29 GB de escrituras por hora antes de gastos adicionales. Informar del uso de disco y desgaste potencial. La tasa variable, un grupo de imágenes extra, el índice, las cabeceras y un guardado concurrente pueden elevar el máximo. Indicar cuota, estimación y uso real por separado. El modo en disco también necesita una cola acotada en memoria.

## Metas pendientes

| Caso | Objetivo del proyecto | Verificación prevista |
|---|---|---|
| Motor en reposo con interfaz cerrada | CPU < 1 %, RAM < 50 MB | Proceso de UI ausente y captura apagada. Observar 10 min tras estabilizar |
| Captura 1080p60 por hardware | CPU < 3 %, RAM < 200 MB sin búfer | 20 Mbps, todas las pistas. Medir 10 min RAM y disco por separado. Registrar pérdida de cuadros, VRAM y motor de codificación |
| Juego | Pérdida de FPS < 5 % | Escena repetible sin motor, con motor inactivo y con captura. Registrar también los peores tiempos de cuadro |
| Procesamiento de audio | Latencia añadida < 20 ms | Misma ruta física, señal de referencia y comparación con DSP desactivado. Medir cadena completa |
| Interfaz | RAM < 150 MB, CPU sin interacción < 1 %, animación ≥ 60 FPS | [Ensayo de frameworks](interfaz.md), con datos en reposo y señal continua por separado |
| Instalador | < 30 MB | Medir el artefacto final en bytes, incluidos los recursos que se distribuyan |

### Cómo evitar resultados engañosos

- Registrar commit, compilador, modo de energía, resolución, frecuencia, calidad del juego, códec, bitrate, perfil, duración y número de fuentes. Mantener fuente de alimentación y condiciones térmicas comparables. Repetir al menos cinco veces y alternar orden con y sin captura. Publicar valores individuales anonimizados y mediana, además de p95 y máximo cuando corresponda.
- Medir tiempo CPU del árbol completo de Lumiq dividido entre tiempo transcurrido y procesadores lógicos, multiplicado por 100. Informar también de DWM y procesos de audio o códec por separado en comparación con la línea base. Muestrear cada segundo. Registrar memoria privada residente y comprometida. Mostrar MB totales y desglosar solo el búfer de paquetes **realmente contabilizado** en cada métrica, sin descontar la estimación teórica. Conservar las demás colas, índices y sobrecostes en el presupuesto.
- Utilizar [Windows Performance Toolkit](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/) para analizar CPU, GPU, copias y E/S. Buscar lecturas de superficies de vídeo, transferencias entre adaptadores y esperas de sincronización. Contrastar contadores del codificador con las trazas y los cuadros decodificables del archivo. Una carga baja de CPU no demuestra por sí sola que se evitó descargar fotogramas.
- Usar prueba integrada del juego o trazas ETW compatibles con [PresentMon](https://github.com/GameTechDev/PresentMon), sin inyección ni superposición. Pérdida de FPS = 100 × (1 − FPS con captura ÷ FPS base). Publicar también percentiles de tiempo de cuadro, duración de tirones y efecto de guardar el clip. Probar escenarios limitados por CPU y por GPU.
- Para audio, comparar el retardo con DSP conectado y en bypass mediante impulso y referencia sincronizada. Si se incluye el recorrido físico, restar su medición base y publicar ambos. Repetir por frecuencia, período y configuración. Registrar mediana, p95, máximo, cortes y desfase al inicio y final de una sesión larga. No inferir latencia solo por el tamaño del bloque.
- Conservar trazas, grabaciones y registros crudos exclusivamente en local. Publicar únicamente mediciones saneadas, limitaciones y procedimiento. Antes de afirmar compatibilidad con AMD, Intel o 4K, repetir en equipo adecuado.

## Pruebas manuales para las fases siguientes

| Fase | Prueba que se debe poder ejecutar | Resultado esperado |
|---|---|---|
| 2 | Abrir dos aplicaciones con audio de prueba, agruparlas, silenciar, cambiar de salida, cerrar, relanzar y probar árbol hijo | Niveles restaurables y aislamiento según la [matriz de audio](audio.md). Sin incorporar fuentes ajenas |
| 2 | Denegar permiso al micrófono, quitar dispositivo, usar sesión exclusiva y cambiar de usuario | Fallo visible, recuperación controlada, sin sustitución silenciosa |
| 3 | Guardar antes de llenar el anillo, con 15 s, 60 s y 600 s, y durante grabación manual. Repetir en disco y al borde de la cuota | Vídeo decodificable desde el inicio, duración informada, cinco pistas identificadas y memoria acotada |
| 3 | Cambiar tamaño, monitor, foco, modo de pantalla o dispositivo. Cerrar el juego y bloquear Windows | No capturar otra ventana. Indicador visible y finalización segura. Sin DLL ni hooks |
| 3 | Barrido por GPU, H.264, HEVC, AV1, resoluciones de 720p a 4K y 30, 60, 120, 144 FPS | Matriz de soporte real y errores explícitos. Sin conversión silenciosa a CPU |
| 4 | Recorrer con teclado y Narrador. Cambiar DPI y tema, mover una fuente sin ratón, minimizar y cerrar | Equivalencia de acciones, sin animación de fondo y sin proceso de UI al cerrar |
| 4 | Recortar en punto seguro y entre puntos seguros, cambiar una pista, exportar a 25 MB y simular falta de espacio | Comparar paquetes de vídeo cuando se copien. Verificar duración, niveles, tamaño y original intacto |
| 5 | Probar DSP por etapa, ruido, silencio, cambios de perfil y atajos en conflicto | Sin saturación ni pérdida de permisos, medir latencia y artefactos |
| 6 | Instalar en Windows limpio, cancelar actualización, ensayar firma no válida, interrumpir instalación y restaurar | Rechazo seguro y retorno verificable a la versión anterior sin perder clips |
| 7 | Probar carga y descarga, suspensión, múltiples clientes y validación con herramientas WDK en máquina de pruebas | Publicar resultados y elegibilidad de certificación antes de distribuir |

El inventario inicial corresponde a la fase 1. La [fase 2](fase-2.md) incorpora dos ejecutables de diagnóstico y [mediciones de micrófonos, sesiones y rendimiento](fase-2-validacion.md). Las demás funcionalidades siguen pendientes.
