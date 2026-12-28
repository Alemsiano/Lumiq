# Audio y riesgo de enrutamiento

**Actualización de fase 2** · [Aislamiento y niveles](fase-2.md) y [validación de las mezclas](fase-2-validacion.md). Se midió el efecto del volumen y del silencio en una salida física y otra virtual. La distribución de la v1 se hará sin comprar certificados. Cualquier importe de la sección de firma corresponde exclusivamente al estudio futuro de la v2.

La pregunta que decide la v1 es **qué pasa en la pista de un juego cuando se baja su volumen o se silencia en Windows**. La documentación de captura por proceso delimita los procesos incluidos. Por sí sola no establece que el nivel capturado sea independiente en todos los dispositivos y escenarios. En las dos salidas probadas el nivel capturado siguió los ajustes de la sesión.

## Qué se puede ofrecer sin controlador propio

| Necesidad | Ruta propuesta | Límite que verá el usuario |
|---|---|---|
| Agrupar Juego, Chat, Multimedia y Auxiliar | Enumerar sesiones en cada salida activa. Controlar las sesiones correspondientes a una aplicación. Guardar la regla localmente | Son grupos lógicos. No aparecen como nuevas salidas del sistema |
| Volumen y silencio de escucha | [ISimpleAudioVolume](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nn-audioclient-isimpleaudiovolume) para sesiones compartidas | Cambia el volumen de Windows de esa sesión. Las exclusivas y las compartidas entre procesos requieren tratamiento explícito |
| Escuchar y grabar con balances distintos | Ganancia de escucha en la sesión y ganancia de grabación sobre el contenido que llegue por proceso | Si la captura sigue la atenuación o el silencio, no se puede recuperar lo perdido. Nunca compensar un silencio con ganancia extrema |
| Procesamiento y grabación del micrófono | Entrada WASAPI elegida, permiso explícito y DSP local de grabación | Un micrófono procesado seleccionable en otras aplicaciones exige una ruta virtual o una integración compatible |
| Ecualizar el juego en auriculares | Procesar su copia para el archivo | Para la escucha directa, la señal original sigue sonando. Reproducir otra copia con DSP puede duplicarla, generar eco y añadir latencia |
| Entregar la mezcla a otro programa | Guardar pistas y exportar una mezcla en archivo. Evaluar salidas existentes elegidas voluntariamente | No se instala una entrada de emisión virtual. No se garantiza que un tercero pueda recibir la mezcla en vivo |
| Proteger conversaciones | Incluir únicamente árboles y entradas elegidos. Mostrar toda fuente que no pueda separarse | Sin sustitución automática por audio global. Un árbol con varias pestañas puede contener distintas fuentes |

## Orden de trabajo en fase 2

1. **Descubrir sesiones.** Inicializar COM MTA en el hilo dedicado. Por cada salida, [registrar las notificaciones y llamar a GetCount](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessionmanager2-registersessionnotification). Conciliar la enumeración inicial y las altas sin duplicados. Seguir bajas, cambio de salida, desconexiones y cambios de nivel realizados por programas externos.
2. **Identificar.** Una aplicación puede abrir varias sesiones. [GetProcessId](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessioncontrol2-getprocessid) también puede indicar que una sesión agrupa procesos. Usar clave de paquete o identidad del ejecutable local, nunca un PID como regla persistente. Verificar el inicio de cada proceso ante reutilización de PID. Mostrar las fuentes ambiguas para resolverlas manualmente. No asignar automáticamente procesos protegidos o inaccesibles.
3. **Controlar sin destruir niveles.** Conservar valor base, ganancia individual y de grupo por separado. Componer el silencio como OR lógico. Recalcular desde valores independientes al mover un fader. Un cambio externo mientras el grupo está silenciado se concilia al reactivarlo. Distinguir los eventos originados por Lumiq. Al salir o fallar, restaurar únicamente los valores que sigan perteneciendo a Lumiq. Probar recuperación tras cierre abrupto y permiso denegado.
4. **Capturar.** Evaluar `ActivateAudioInterfaceAsync` con [AUDIOCLIENT_ACTIVATION_PARAMS](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ns-audioclientactivationparams-audioclient_activation_params) y modo de inclusión del árbol. Según el [ejemplo oficial](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/), incluye procesos hijo, puede devolver silencio y es independiente de la salida física concreta. Evitar aceptar dos raíces solapadas. No prometer separación por pestaña ni por sesión interna del mismo proceso.
5. **Alinear.** Usar captura por eventos cuando sea compatible y marcas de posición y tiempo de WASAPI. Normalizar a 48 kHz en el mezclador, conservar desfases, insertar silencio marcado ante huecos y medir deriva frente al reloj de vídeo. Tratar por separado mute, inactividad y fallo de captura.
6. **Comprobar latencia.** Para la entrada de micrófono evaluar períodos compatibles con [audio de baja latencia de Windows](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio). Medir antes de decidir tamaños. El DSP de fase 5 prevé ecualizador paramétrico, puerta con histéresis, compresor y supresión de ruido desacoplable. Medir cada etapa y su conjunto. Si una opción de supresión necesita C o C++, solicitar aprobación antes de incorporarla.
7. **Teclas y perfiles.** Registrar atajos en el motor, detectar conflictos y no tomar combinaciones reservadas. Seleccionar perfiles por aplicación reconocida, permitir selección manual y mantener preferencias de privacidad por encima de cualquier perfil. Nunca habilitar el micrófono por un cambio de juego sin consentimiento.

### Experimento que condiciona las mezclas

Utilizar dos fuentes de prueba autorizadas con tonos diferentes, A y B, y una entrada de micrófono opcional. Enviar A a Juego y B a Chat. Registrar de forma local nivel RMS, picos, pérdidas y estado de sesión, con la misma ventana de tiempo antes y después de cada acción. No publicar audio ni nombres reales.

| Cambiar solo una variable | Qué medir | Decisión |
|---|---|---|
| Ganancia de grabación de A a cero | Pista A, B y nivel de reproducción A | B y escucha A deben conservar su nivel |
| Sesión de escucha A al 100 %, 50 %, 0 % y mute | Nivel en la pista A y en salida, comparar con B | Marcar si la captura es previa o posterior al volumen y al silencio en esa ruta |
| Silenciar el grupo y reabrir A | Sesiones nuevas, restauración y asignación | No perder niveles individuales, evitar saltos al desmutear |
| Abrir un proceso hijo de A y cambiarlo de salida | Aislamiento, doble suma y continuidad | Una única contribución por origen autorizado |
| Retirar el dispositivo, reiniciar audio o cerrar A | Errores, reintentos y selección | Silencio o pausa informados, sin capturar otra fuente |

Probar primero con una salida física. Repetir con Bluetooth, HDMI y dispositivos virtuales si están disponibles. Verificar el caso exclusivo y [las restricciones de audio protegido](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording). Si falla el aislamiento, marcar la combinación como incompatible. La aprobación de este diseño no equivaldrá a aceptar una reducción de las dos mezclas sin revisar los datos.

## Compatibilidad de Windows

El mínimo documentado del modo por proceso es la compilación **20348**. [Windows 10 22H2 usa 19045](https://learn.microsoft.com/en-us/windows/release-health/release-information/). La referencia de diseño será Windows 11 x64. Para Windows 10 se propone evaluar controles de sesión y, solo con permiso específico, captura de una salida completa más micrófono. Deshabilitar controles de separación donde falte la capacidad. Si ese modo requiere mantener una segunda arquitectura, consultar antes de cambiar el alcance. No hay dependencia de controles de enrutamiento privados de Windows.

## Versión 2 y firma del controlador

**Separar el riesgo del kernel del lanzamiento de v1.** Evaluar un controlador virtual mínimo con extremos de reproducción para canales y un extremo de captura para la mezcla procesada. Mantener políticas, DSP y archivos en espacio de usuario. Estudiar [ACX y KMDF](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/acx-audio-class-extensions-overview). La existencia de [windows-drivers-rs](https://github.com/microsoft/windows-drivers-rs) no garantiza cobertura de audio ni preparación para producción. Su proyecto advierte sobre madurez. Primero demostrar en una máquina de pruebas carga, descarga, sincronización, flujos, suspensión y recuperación, con WDK y verificadores.

Si faltaran enlaces seguros para contratos obligatorios del WDK, presentar evidencia de ese bloqueo. La alternativa mínima a valorar sería una capa de entrada y callbacks ACX/KMDF en C limitada al kernel y con ABI acotada. Todo el procesamiento seguiría en Rust. **Requiere aprobación previa.** No se ha adoptado código C ni C++.

| Verificación para distribución | Implicación |
|---|---|
| [Política de firma de kernel](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-) | El controlador nuevo debe pasar por el portal de Microsoft. La firma privada de un binario no sustituye esa firma |
| [Inscripción en Windows Hardware Developer Program](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register) | Organización verificable, administrador global de Microsoft Entra, contacto legal, acuerdos, cuestionario y certificado EV |
| [Requisitos de certificados](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs) | Mantener al menos un EV válido asociado a la cuenta en el envío. Microsoft admite para envíos individuales un Authenticode registrado según la vía. Usar SHA-2 y /fd sha256. Revisar reglas específicas de cada envío |
| [Vías de firma de Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings) | La atestación se documenta para pruebas. Para distribución comercial por Windows Update, planificar WHCP con pruebas HLK, envío de resultados y revisión del programa aplicable al dispositivo virtual |

### Costes que se pueden sostener con fuentes

[SSL.com publica 349 USD por un año de EV](https://secure.ssl.com/certificates/ev-code-signing/buy) en la consulta de esta fase. Es un ejemplo de proveedor admitido por Microsoft, no una tarifa de Microsoft ni el coste total. El [proveedor advierte](https://www.ssl.com/products/software-integrity/code-signing/ev/) que un YubiKey corriente podría no cumplir para HLK. Antes de comprar, confirmar custodia de clave en hardware o servicio compatible, validación de empresa, impuestos y renovación.

La documentación de registro permite crear el directorio Entra sin coste. Las páginas revisadas no establecen una tarifa universal por certificación y ensayo de este controlador. Dejar pendientes una cotización de laboratorio si hace falta, equipo HLK, mantenimiento y cualquier cargo del portal aplicable a la entidad. Verificar de nuevo al inicio de la v2. **Gasto autorizado y realizado en esta fase por certificados o firma, 0 USD.**
