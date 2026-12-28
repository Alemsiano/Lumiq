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

Los crates de la fase 1 solo contienen documentación. El arnés de pruebas debe terminar sin fallos y con **cero pruebas funcionales**. Para verificar el entorno de compilación, comprueba que Cargo enumera los nueve miembros y que el enlazador MSVC genera los ejecutables de prueba. La primera auditoría descarga avisos de RustSec y puede requerir acceso a la red.

## Criterios de revisión

- Código de producto en Rust. Aísla el FFI, explica los invariantes de cada bloque `unsafe` con un comentario `SAFETY` y cubre fallos y liberación de recursos. Solicita aprobación previa para introducir otro lenguaje o una API no documentada.
- Antes de ampliar la lista de licencias, revisa cada dependencia directa y transitiva, sus fuentes y avisos. Revisa SDK, archivos redistribuidos, tipografías y patentes por separado. Registra versión, licencia, riesgos y alternativas.
- Incluye pruebas de regresión, medidas reproducibles y lista de pruebas manuales pendientes. No presentes resultados de una simulación como mediciones sobre un juego.
- Ningún volcado, credencial, correo personal, ruta de usuario, identificador del dispositivo, partida o grabación privada en código, informes, capturas ni metadatos. Configura una dirección noreply para Git. Inspecciona los archivos en preparación y todos los commits salientes antes de cada envío.
- Ejecuta [Gitleaks](https://github.com/gitleaks/gitleaks) con `gitleaks git --redact` sobre el historial local. Inspecciona también la salida de `git diff --cached --check` y el contenido real de los binarios que vayas a distribuir. No envíes secretos a un servicio externo.
- No crees etiquetas de versión durante la fase de diseño. Una versión exige instalador firmado, comprobación de integridad, reversión probada y consentimiento del usuario.
