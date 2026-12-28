# Lumiq

Mezclador de audio por aplicación y grabador local de clips para Windows 11 x64. Proyecto en Rust con prioridad en el rendimiento durante el juego.

**Fase 1 en revisión.** Este repositorio contiene diseño y preparación del proyecto. Todavía no hay aplicación ejecutable, controlador ni instalador. No captura audio ni vídeo.

## Alcance previsto

- Juego, Chat, Multimedia, Micrófono y Auxiliar. Controles por sesión y mezcla de grabación por pistas.
- Repetición de 15 segundos a 10 minutos, grabación manual, biblioteca y editor local.
- Codificación de vídeo por hardware tras validar la GPU. Sin inyección, enganches en juegos ni telemetría.
- Interfaz nativa independiente del motor. Sin cuentas, servicios de nube, red social ni aplicación móvil.

La versión 1 utilizará los controles que ofrece Windows. Los grupos de aplicaciones no aparecerán como dispositivos virtuales. La separación de audio por proceso en Windows 10 22H2 queda fuera del mínimo documentado por Microsoft.

## Participar

Consulta la [guía de contribución](CONTRIBUTING.md) y el [historial](CHANGELOG.md). La licencia del proyecto es [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a tu elección.
