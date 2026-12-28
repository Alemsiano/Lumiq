//! Sesiones compartidas y captura autorizada por árbol de procesos en Windows.
//! El hilo propietario conserva COM y las interfaces durante toda la operación.

#[allow(unsafe_code)]
mod wasapi;
pub use wasapi::{Audio, Capture, Packet, Session, Watch};

/// Nivel lineal de escucha y silencio, independientes entre sí.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    /// Ganancia entre 0 y 1.
    pub gain: f32,
    /// Silencio de la sesión, sin alterar el valor del fader.
    pub muted: bool,
}

impl Level {
    /// Combina factores partiendo siempre del nivel original.
    pub fn mix(self, application: Level, channel: Level) -> Option<Level> {
        let gains = [self.gain, application.gain, channel.gain];
        gains
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
            .then(|| Level {
                gain: gains.into_iter().product(),
                muted: self.muted || application.muted || channel.muted,
            })
    }
}
