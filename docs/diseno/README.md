# Propuesta visual de Lumiq

Estas siete láminas son **maquetas estáticas para aprobación**. Las escenas de Costa Sur son ilustraciones generadas de un juego ficticio. No son capturas del equipo. Niveles, tiempos, controles y atajos ilustran estados posibles. No hay un framework seleccionado ni una interfaz ejecutable.

[Inicio](#inicio) · [Mezclador](#mezclador) · [Clips](#clips) · [Editor](#editor) · [Ajustes](#ajustes) · [Primer uso](#primer-uso) · [Avisos](#avisos)

## Inicio

![Inicio de Lumiq con búfer activo, guardado de los últimos 60 segundos y grabación manual](inicio.png)

La acción principal guarda lo que ya ocurrió. La contigua inicia una sesión desde ahora. Antes de activar la captura, el espacio principal mostrará la fuente y el consentimiento pendientes. El fondo procede de una portada o miniatura local en caché. Evitar reproducir vídeo de forma continua.

## Mezclador

![Cinco canales en la mezcla de grabación y filtro paramétrico del micrófono](mezclador.png)

Una sola disposición para las dos mezclas mantiene cada canal en su sitio. Al cambiar a **Escucha**, indicar que los controles modifican sesiones de Windows y avisar si la pista depende de ellas. Evitar retorno accidental del micrófono. La columna activa muestra el detalle inferior. Los números de nivel y la escala del medidor tienen funciones distintas. El porcentaje representa el ajuste del fader y el medidor muestra señal.

La fila de fuente se podrá expandir para ver todas las aplicaciones con ganancia individual, silencio y selector de canal. Arrastrar una fila al nuevo canal o usar **Mover a** con teclado. El micrófono es una entrada, no un destino arbitrario de reproducción. El ecualizador tendrá frecuencia, ganancia y Q editables de forma numérica además de nodos. Puerta, compresor y supresión compartirán esa zona de detalle en la fase de DSP.

## Clips

![Biblioteca agrupada por juego con un clip seleccionado y previsualización silenciosa](clips.png)

Solo la miniatura enfocada o señalada después de una breve espera solicita una vista previa sin audio. Se cancela al abandonar el elemento. Las demás se mantienen como imágenes de resolución limitada. En modo ligero, reproducción manual. La lista es la alternativa a la cuadrícula. Al volver, restaurar foco y posición.

## Editor

![Editor con los cinco canales, selección de 10 a 40 segundos y límite de 25 MB](editor.png)

El ejemplo recorta 30 s. Mover los extremos o editar tiempos. Cada pista conserva su nombre, color, nivel y botón de silencio. Mostrar si se copiará el vídeo, si el inicio se ajustará a un punto de corte seguro o si será necesario recodificar. El límite se aplica al archivo final. La exportación conserva el original.

## Ajustes

![Tema claro con modo ligero, controles de vídeo, búfer, ubicación y coste aproximado](ajustes.png)

La selección de hardware propone solo combinaciones verificadas. La estimación incluye el audio en el ejemplo de [presupuesto de memoria](../pruebas.md). La opción de disco muestra cuota y espacio disponible. Las teclas de los dibujos son propuestas configurables sujetas a colisiones. El modo ligero desactiva los efectos. La vista clara ilustra el tratamiento visual de esta opción.

## Primer uso

![Asistente de primera ejecución con exclusión inicial del chat y el micrófono](asistente.png)

1. Revisar fuentes de audio con chat y micrófono excluidos de partida.
2. Elegir ventana o monitor, formato compatible y carpeta. Mostrar el coste de la repetición.
3. Confirmar atajos y explicar indicador, pausa y comportamiento al cerrar. La activación se hace desde Inicio. Omitir el asistente mantiene la captura apagada.

## Avisos

![Paleta de comandos, indicador persistente, confirmación y error de espacio](acciones.png)

Ctrl+K abre la paleta con la interfaz activa. Escape cancela. El aviso de éxito aparece solo al finalizar el archivo. El indicador, la confirmación y el error son estados distintos. El motor presentará su indicador en una ventana propia sin tomar el foco. Si no se puede asegurar su visibilidad en un modo exclusivo, se avisará y se propondrá modo sin bordes antes de iniciar. Validar que el indicador no contamine el clip. El sonido opcional de confirmación se mantiene fuera de la mezcla. Un sonido no sustituye el indicador de privacidad.

## Sistema de diseño

| Elemento | Propuesta |
|---|---|
| Composición | Referencia de 1440 × 940. Navegación de 218 unidades, perfil e indicador fijos, contenido alineado a la izquierda. En ventanas estrechas compactar barra, desplazar canales y apilar detalles sin ocultar un control esencial |
| Superficies | Base oscura `#0C1422`, vidrio sobre `#2B3A52`, texto `#F4F8FF`, secundario `#B8C7DB`, acento `#7CE9D5`, captura `#FF8B90`. Tema claro con base `#E9EFF6`, texto `#13273A` y acento `#00665B` |
| Color e identidad | Cada canal mantiene icono, nombre y color entre mezclador y editor. El acento manual o extraído de una portada local se limita a superficies que pasen el contraste. El estado de captura mantiene su etiqueta |
| Tipografía | Segoe UI del sistema, variante variable cuando esté disponible. Texto de 16 a 18 unidades, títulos de 24 a 36, cifras alineadas para tiempo y niveles. Iconos lineales de 20 a 24 |
| Espacio | Base de 4 unidades. Separación habitual de 8, 12, 16, 24 y 32. Bordes de una unidad, radios de 10 a 12 para controles y de 16 a 22 para superficies. Las sombras separan planos |
| Materiales | [Mica en la ventana y Acrylic en superficies transitorias](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops). Probar [DWM y el tipo de fondo admitido](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type), con fondo sólido si falla. Evitar desenfoque por cada panel. Un shader propio requeriría evidencia de una carencia y su coste |
| Movimiento | Respuesta al pulsar de 150 ms, cambio de mezcla de 180 ms, miniatura a editor de 240 a 280 ms con resorte amortiguado. El fader sigue el puntero sin retardo. Parar al estabilizarse. Minimizada o durante un juego, sin desenfoque ni animación ornamental. Con movimiento reducido, transición inmediata |

### Contraste y accesibilidad

Se calcularon razones entre los colores nominales del texto y muestras puntuales del fondo de las láminas PNG, con la fórmula de [luminancia relativa de WCAG 2.2](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html). Posiciones en píxeles desde la esquina superior izquierda. Se compara el fondo cerca del texto, sin contar el suavizado del borde de los caracteres.

| Lámina y muestra | Texto | Fondo | Razón |
|---|---|---|---|
| Mezclador, 675 × 117 | #B8C7DB | #152E3D | 8,21 a 1 |
| Mezclador, 272 × 258 | #F4F8FF | #233347 | 12,05 a 1 |
| Mezclador, 390 × 870 | #B8C7DB | #1F2C41 | 8,18 a 1 |
| Ajustes, 646 × 118 | #425870 | #DAE4EC | 5,69 a 1 |
| Ajustes, 988 × 550 | #00665B | #E5EFF0 | 5,88 a 1 |
| Ajustes, 737 × 349 | #13273A | #E3EBF3 | 12,65 a 1 |
| Inicio, 695 × 401 | #F4F8FF | #2F3441 | 11,68 a 1 |
| Inicio, 558 × 308 | #F4F8FF | #17222F | 15,09 a 1 |
| Asistente, 1160 × 353 | #B8C7DB | #20293F | 8,43 a 1 |

Son comprobaciones puntuales. Sigue pendiente probar **todos** los estados con fondos extremos, controles e indicadores de foco, alto contraste, movimiento y transparencia reducidos, escalado entre monitores y Narrador. El objetivo es 4,5 a 1 para texto normal y 3 a 1 para texto grande y elementos gráficos esenciales. Si el fondo cambia demasiado, elevar la opacidad o usar base sólida. Ofrecer nombres, roles, valores, orden de tabulación y acciones accesibles. Evitar que el lector anuncie cada cambio instantáneo del medidor.

Las [fuentes SVG](fuentes/) se conservan con su [ilustración original y prompt](fuentes/README.md). Para decidir la tecnología, ver la [comparación y el protocolo](../interfaz.md).
