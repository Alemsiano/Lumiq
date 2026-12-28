# Lumiq

Mezclador de audio por aplicación y grabador local de clips para Windows 11 x64. Proyecto en Rust con prioridad en el rendimiento durante el juego.

**Fase 2 · Audio básico implementado.** Hay dos utilidades de consola para Windows 11 x64. Se probaron micrófonos, aislamiento, sesiones multiproceso y cambios entre dispositivos ya conectados. Falta observar una conexión y retirada física durante la captura. La interfaz, la grabación de vídeo y el instalador siguen pendientes. Se prevé distribución gratuita por GitHub, sin controlador propio ni certificados de pago.

## Probar el aislamiento

En Windows 11 x64, con Rust MSVC y una salida de audio disponible, ejecuta en una terminal abierta desde la raíz del proyecto

```powershell
cargo run --release --locked -p lumiq-audio -- aislamiento
```

Se oyen dos tonos suaves durante unos cinco segundos. Solo se capturan los dos procesos de prueba, sin micrófono ni archivos de audio. El ensayo se detiene al terminar. Consulta [resultados y comandos de la fase 2](docs/fase-2.md) antes de ajustar aplicaciones reales.

**Límite observado** · Se pueden separar las fuentes, pero en el equipo de pruebas el silencio de una sesión de Windows también suprime su tono en la copia capturada. Mantener la escucha y silenciar solo la copia sí es posible.

## Probar los dispositivos

Desde una terminal visible, puedes observar una conexión sin activar la captura.

```powershell
cargo run --release --locked -p lumiq-audio -- vigilar 60
```

Para medir el micrófono durante cinco segundos, ejecuta `cargo run --release --locked -p lumiq-audio -- microfono sistema 5`. Solo calcula estadísticas locales. Consulta la [guía de cambio automático y pruebas de mezclas](docs/fase-2-validacion.md) para elegir un dispositivo o seguir uno nuevo.

[Revisar las siete pantallas](docs/diseno/README.md) · [Consultar el plan de fases](docs/plan.md) · [Ver resultados y pruebas](docs/pruebas.md)

![Maqueta estática del mezclador de Lumiq en el modo de grabación](docs/diseno/mezclador.png)

## Alcance previsto

- Juego, Chat, Multimedia, Micrófono y Auxiliar. Controles por sesión y mezcla de grabación por pistas.
- Repetición de 15 segundos a 10 minutos, grabación manual, biblioteca y editor local.
- Codificación de vídeo por hardware tras validar la GPU. Sin inyección, enganches en juegos ni telemetría.
- Interfaz nativa independiente del motor. Sin cuentas, servicios de nube, red social ni aplicación móvil.

La versión 1 utilizará los controles que ofrece Windows. Los grupos de aplicaciones no aparecerán como dispositivos virtuales. La separación de audio por proceso en Windows 10 22H2 queda fuera del mínimo documentado por Microsoft.

## Documentación técnica

| Documento | Contenido |
|---|---|
| [Ensayo de fase 2](docs/fase-2.md) | Cómo reproducir la prueba de dos procesos y entender las mediciones |
| [Validación de audio](docs/fase-2-validacion.md) | Micrófono, cambio automático, árboles de procesos, sesiones compartidas, rendimiento y límites de las dos mezclas |
| [Enrutamiento de audio y firma](docs/audio.md) | Qué sucede en la pista al silenciar una aplicación y qué requiere la v2 |
| [Arquitectura](docs/arquitectura.md) | Cómo separar procesos, mantener fotogramas en GPU y guardar cinco pistas |
| [Interfaz nativa](docs/interfaz.md) | Cómo comparar egui, iced y Slint con las mismas escenas |
| [Diseño](docs/diseno/README.md) | Qué verá el usuario al configurar, mezclar, guardar y editar |
| [Pruebas](docs/pruebas.md) | Qué se comprobó, cómo reproducirlo y qué metas siguen sin medir |
| [Plan](docs/plan.md) | Qué riesgos condicionan cada entrega |

## Participar

Consulta la [guía de contribución](CONTRIBUTING.md) y el [historial](CHANGELOG.md). La licencia del proyecto es [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a tu elección.
