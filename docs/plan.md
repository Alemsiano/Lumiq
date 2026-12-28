# Fase 1 · Decisiones y próximos pasos

**Estado** · Diseño visual y arquitectura de la v1 aprobados. [Fase 2 implementada y validada con dispositivos activos](fase-2-validacion.md). Falta la comprobación de conexión física durante la captura. Presupuesto de software y publicación de la v1 de 0 USD.

## Decisiones aprobadas para la v1

1. Windows 11 x64 como objetivo principal. Evaluar Windows 10 22H2 únicamente en modalidades que se puedan verificar sin degradar el diseño.
2. V1 sin controlador. Mezclar copias por árbol de procesos para la grabación y usar sesiones de Windows para la escucha. La primera prueba valida el aislamiento, en particular el comportamiento al silenciar. Ver [audio y firma](audio.md).
3. Motor de usuario separado de la interfaz, tubería local y captura GPU con paquetes codificados. Probar la ruta común de Windows antes de asumir el coste de integrar SDK específicos. Ver [arquitectura](arquitectura.md).
4. Probar las [siete maquetas](diseno/README.md) en prototipos nativos equivalentes en la fase 4. Seleccionar tecnología por coste medido y accesibilidad según el [protocolo de interfaz](interfaz.md).
5. Entregas pequeñas, local primero, sin telemetría. La [integración continua](../.github/workflows/windows.yml) valida el proyecto en Windows. Publicación y verificación del instalador se incorporan en la fase 6.

## Hitos y condiciones de salida

En todas las fases con software se requiere compilación, formato, Clippy, pruebas, auditoría de dependencias, revisión de privacidad e instrucciones reproducibles. Publicar mediciones, fallos y cobertura real. La falta de equipo para una prueba se documenta como pendiente. Antes de modificar objetivos, incurrir en gastos o introducir código distinto de Rust se solicitará una decisión.

| Fase | Trabajo verificable | Cómo decidir si avanza |
|---|---|---|
| 1 · Investigación y diseño | Repositorio público, licencia, espacio de trabajo documental, CI, arquitectura, riesgos, pantallas y ensayos | Reproducir [validación local](../CONTRIBUTING.md), revisar resultados y recibir aprobación. Sin binario del producto |
| 2 · Audio básico | Descubrir sesiones, observar cambios, controlar volumen y silencio por aplicación y grupo, recordar reglas y capturar procesos separados. Utilidad de prueba local antes de la interfaz gráfica | Probar dos fuentes, aislamiento, cambios de dispositivo y persistencia. Medir motor ocioso y documentar qué mezclas permite cada ruta |
| 3 · Clips | Probar origen, conversión en GPU y codificador por separado. Integrar marcas temporales, audio multicanal, anillo, disco, teclas, grabación manual e indicador | Verificar archivos y cinco pistas, memoria, pérdida de cuadros, CPU e impacto en el juego. Publicar matriz de configuración real |
| 4 · Interfaz y edición | Validar aprobación visual, ejecutar comparación, presentar resultados y elegir framework. Construir asistente, Inicio, Mezclador, Clips, Editor y Ajustes. Incorporar accesibilidad, paleta, avisos y modo ligero | Probar navegación, edición sin pérdida cuando proceda, límites de exportación, cierre del proceso y presupuestos de UI |
| 5 · Procesamiento | Integrar cadena de filtros, controles de curva, dinámica, supresión y perfiles por juego con atajos | Medir latencia, carga y calidad de señal con DSP activo y desactivado |
| 6 · Distribución | Preparar instalación, actualización firmada con permiso, reversión, documentación y versión semántica automatizada | Verificar tamaño, instalación limpia, rechazo de paquetes inválidos y recuperación. Publicar solo versiones verificadas |
| 7 · V2 | Validar viabilidad Rust y certificación de dispositivos virtuales antes de desarrollar un controlador | Requiere aprobación independiente de tecnología y costes. Ensayar en entorno aislado y seguir requisitos de Microsoft |

## Registro de riesgos

| Riesgo | Señal para actuar | Respuesta propuesta |
|---|---|---|
| Mezcla de escucha y grabación acopladas | La pista de A cambia al silenciar su sesión | Exponer la limitación. Consultar si bloquea la v1 antes de cambiar el alcance |
| Filtración entre fuentes | Voz ajena en el archivo, procesos solapados, origen ambiguo | Detener esa fuente, informar y pedir selección específica. Nunca ampliar a todo el escritorio o salida por defecto |
| Copia de vídeo a RAM o GPU saturada | Trazas de lectura, esperas o pérdida de FPS | Cambiar ruta solo con pruebas comparables. Desactivar primero efectos y trabajo no esencial |
| Audio desfasado | Deriva acumulada, huecos y relojes no alineados | Medir posición de audio y tiempos de vídeo, compensar con remuestreo acotado y marcar discontinuidades |
| Presión de memoria y disco | Bitrate variable, varias instantáneas o cuota agotada | Limitar retención, mostrar consumo real y opción de disco. Fallar con aviso sin tocar clips previos |
| Interfaz demasiado costosa | Repaints en reposo, RAM o GPU fuera de objetivo | Comparar backends, ajustar caché y suscripciones. No desarrollar un renderizador nuevo sin mediciones |
| Dependencia o códec con condiciones imprevistas | Licencia nueva, SDK restringido, coste de uso o distribución | Revisar avisos, opciones FFI y condiciones legales por separado. Detener integración o publicación afectada |
| Firma y compatibilidad del kernel | Falta de entidad, EV, soporte WDK o prueba HLK | Mantener el controlador fuera de v1. La investigación de la v2 no autoriza ningún gasto |

Cada componente propio que sustituya una opción existente necesitará un registro con problema reproducible, opciones consideradas, configuración de prueba, datos comparables, diferencia obtenida y coste de mantenimiento. No hay una excepción concedida en esta fase.
