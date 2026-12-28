# Contribuir a Lumiq

El desarrollo se organiza por fases. Antes de empezar una función, comprueba que su fase haya sido aprobada. Propón un cambio pequeño, explica cómo reproducirlo y usa Conventional Commits, por ejemplo `docs: aclarar el alcance de la captura`.

## Validación local en Windows x64

Usa Git, [Rust estable con MSVC](https://rustup.rs/), Visual Studio Build Tools con herramientas de escritorio C++ y Windows SDK para enlazar Rust. No se compila código de producto en C++. Instala rustfmt y Clippy con `rustup component add rustfmt clippy`. Para la auditoría usa [cargo-deny](https://embarkstudios.github.io/cargo-deny/) 0.22.3, disponible con `cargo install cargo-deny --version 0.22.3 --locked` o como binario de la publicación oficial con suma verificada.

Desde la raíz del repositorio, ejecuta en PowerShell

```powershell
cargo metadata --locked --no-deps --format-version 1
cargo fmt --all -- --check
cargo build --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check
cargo doc --workspace --no-deps --locked
```

Comprueba que Cargo enumera nueve miembros. Las pruebas normales usan datos sintéticos y no abren dispositivos de audio. Para el ensayo optativo en Windows consulta la [guía de fase 2](docs/fase-2.md). No lo ejecutes sin una salida autorizada. La auditoría de RustSec puede requerir red.

## Criterios de revisión

- Código de producto en Rust. Aísla el FFI, explica los invariantes de cada bloque `unsafe` con un comentario `SAFETY` y cubre fallos y liberación de recursos. Solicita aprobación previa para introducir otro lenguaje o una API no documentada.
- Antes de ampliar la lista de licencias, revisa cada dependencia directa y transitiva, sus fuentes y avisos. Revisa SDK, archivos redistribuidos, tipografías y patentes por separado. Registra versión, licencia, riesgos y alternativas.
- Incluye pruebas de regresión, medidas reproducibles y lista de pruebas manuales pendientes. No presentes resultados de una simulación como mediciones sobre un juego.
- Ningún volcado, credencial, correo personal, ruta de usuario, identificador del dispositivo, partida o grabación privada en código, informes, capturas ni metadatos. Configura una dirección noreply para Git. Inspecciona los archivos en preparación y todos los commits salientes antes de cada envío.
- Ejecuta [Gitleaks](https://github.com/gitleaks/gitleaks) con `gitleaks git --redact` sobre el historial local. Inspecciona también la salida de `git diff --cached --check` y el contenido real de los binarios que vayas a distribuir. No envíes secretos a un servicio externo.
- No crees etiquetas de versión durante el desarrollo del diagnóstico. Una publicación exige comprobación de integridad, metadatos de actualización firmados por el proyecto y reversión probada. Las instalaciones requieren consentimiento. Mantener una ruta de distribución gratuita sin certificado de pago.
