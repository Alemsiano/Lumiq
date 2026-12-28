# Comparación de interfaz nativa

**Estado de la decisión** · Comparación documental. La implementación de prototipos queda pendiente de la aprobación del [diseño de las pantallas](diseno/README.md) y del inicio de la fase de interfaz. No hay resultados de FPS, RAM ni CPU de un framework en Lumiq. Ninguno está integrado.

| Candidato | Licencias y encaje | Ventaja a contrastar | Prueba que puede descartarlo |
|---|---|---|---|
| [egui y eframe](https://github.com/emilk/egui) | MIT o Apache-2.0. Interfaz declarada en Rust. Revisar fuentes, backend y conjunto de características por separado | Dibujo inmediato de curva, faders y formas de onda, repintado solicitado por interacción, compatibilidad con AccessKit | Medir coste de reconstruir la vista con cinco medidores. Probar semántica de faders personalizados, caché de miniaturas y composición transparente |
| [iced](https://github.com/iced-rs/iced) | MIT. API en Rust. Evaluar por separado wgpu y tiny-skia | Mensajes y estado separados, posibilidad de contrastar renderizado por GPU con software en reposo y en interacción | Verificar accesibilidad real y foco de los controles personalizados. Medir texturas de galería y congestión de GPU con el juego |
| [Slint](https://docs.slint.dev/latest/docs/rust/slint/) | [GPLv3 y opciones adicionales](https://slint.dev/pricing). La [licencia Royalty-free 2.0](https://slint.dev/legal/royalty-free/) de escritorio requiere atribución y tiene restricciones. Revisar su vigencia para la versión elegida. El lenguaje de marcado propio sigue siendo declarativo aunque se integre con la macro de Rust | Evaluar actualización de propiedades, animación y renderizado al cambiar pocos elementos | Aclarar compatibilidad de su sintaxis con el requisito de Rust, distribución y accesibilidad. Descartar una ruta que exija C++ propio o pagos sin aprobación |

La licencia de Lumiq cubre su propio código. Las licencias de sus dependencias conservan sus obligaciones. Para Slint, no asumir que publicar Lumiq bajo licencia dual permite redistribuir un conjunto enlazado exclusivamente bajo MIT o Apache si se elige GPLv3. En la vía gratuita de escritorio, revisar la atribución mediante el widget de información o la insignia permitida, y la prohibición de exponer sus API. No ampliar la política de cargo-deny sin revisión. Si la interpretación estricta de Rust excluye el marcado, documentar la limitación y resolverla antes de programar esa variante.

## Protocolo comparativo propuesto

Empezar por egui e iced con las mismas entradas. Incluir la comparación de Slint con la ruta en Rust aprobada. Registrar versiones en el lockfile, backend, características, dependencias nativas y tamaño separado. Los prototipos se desecharán o conservarán como herramientas de medición, sin depender de ellos en producción.

1. Compilar en modo de publicación para x64 MSVC, iguales opciones del compilador y sin consola de depuración. Crear la misma ventana física, tipografía, escala, muestras del sistema, bordes, controles y fondo. Usar una fuente de datos determinista sin motor de captura para aislar el coste de la interfaz. Repetir después con el motor activo.
2. Dibujar el mezclador de cinco faders y medidores estéreo, una curva con cinco nodos y el cambio de mezcla. Entregar datos de medidores a la misma frecuencia. Aislar la vista quieta de una vista con señal continua. Usar una galería con el mismo conjunto de miniaturas en caché, una vista previa activa y paso al editor con cinco pistas.
3. Probar tres configuraciones por candidato, siempre que se admitan. Fondo opaco, material nativo y modo ligero. Mantener el tamaño de textura y la tasa de actualización idénticos. Registrar el coste del compositor de Windows además del proceso. No atribuir al framework un fondo que en realidad se haya quedado opaco.
4. Medir arranque frío y caliente, reposo sin señal, medidores activos, ajuste de fader, gesto de arrastre, previsualización, cambio de vista, minimización y cierre. Repetir con el juego en primer plano. Confirmar que el proceso de interfaz desaparece y que la captura no se detiene al cerrar.
5. Validar teclado completo, Narrador, texto y foco con alto contraste, DPI de 100, 125, 150 y 200 %, movimiento reducido y contraste sobre fondos extremos. Verificar que estas capacidades no se pierden al cambiar el renderizador.
6. Registrar cinco repeticiones por condición, con calentamiento de un minuto y ventanas de medición de dos minutos en reposo. En animación concatenar una secuencia reproducible de interacciones. Publicar mediana, percentil 95 de tiempo por cuadro, percentil 99, CPU normalizada, memoria privada, GPU, VRAM y despertares. En reposo comprobar repintados por segundo. Con la ventana a 144 Hz distinguir el ritmo de presentación de la pantalla del ritmo real de la aplicación.

| Tecnología | CPU en reposo | RAM de interfaz | FPS en movimiento | Tiempo p95 | Impacto en juego | Narrador |
|---|---|---|---|---|---|---|
| egui | Sin medir | Sin medir | Sin medir | Sin medir | Sin medir | Pendiente |
| iced | Sin medir | Sin medir | Sin medir | Sin medir | Sin medir | Pendiente |
| Slint | Sin medir | Sin medir | Sin medir | Sin medir | Sin medir | Pendiente |

## Regla de elección

Verificar primero requisitos de distribución, accesibilidad, menos de 150 MB, CPU en reposo inferior al 1 % y al menos 60 FPS en movimiento, con presupuesto orientativo de 16,67 ms por cuadro. Mostrar también el coste conjunto del motor y la interfaz. Entre quienes cumplan, elegir el menor impacto medido en el juego. Si los intervalos se solapan, desempatar por CPU, RAM, coste de mantenimiento y obligaciones de licencia, en ese orden. Si nadie cumple, publicar los perfiles y probar las opciones de los propios frameworks antes de considerar componentes nuevos. No se propone un motor gráfico propio.
