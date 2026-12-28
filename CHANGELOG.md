# Historial de cambios

## Sin publicar

### Fase 2 · Audio básico

- Medición local de micrófonos con indicador de captura y selección fija, predeterminada o automática.
- Cambio de rutas de Lumiq por eventos y ensayo de ida y vuelta entre dispositivos activos. Pendiente la prueba física de conexión y retirada.
- Rechazo de capturas solapadas en un mismo motor y de sesiones de control compartidas entre procesos.
- [Mediciones sobre dos salidas y validación de sesiones multiproceso](docs/fase-2-validacion.md).

- Sesiones de reproducción WASAPI, notificaciones de cambios y captura de un árbol autorizado mediante eventos.
- Diagnóstico con dos tonos, medidas de aislamiento y pruebas de regresión en Rust.
- Ajustes temporales de escucha y asignaciones persistentes por ruta local del ejecutable.
- Distribución de la v1 sin certificados comerciales. Se mantiene la verificación de las actualizaciones mediante firmas propias del proyecto.

### Fase 1 · Aprobada

- Se definieron la licencia dual y las reglas de contribución.
- Se prepararon la estructura de Cargo y la verificación en Windows.
- Se documentaron arquitectura, límites de audio, pruebas previstas y maquetas estáticas.

Los binarios de diagnóstico se compilan localmente. Aún no hay una versión de distribución.
