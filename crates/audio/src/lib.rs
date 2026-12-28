//! Sesiones compartidas y captura autorizada por árbol de procesos en Windows.
//! El hilo propietario conserva COM y las interfaces durante toda la operación.

#[allow(unsafe_code)]
mod wasapi;
pub use wasapi::{
    Audio, Capture, DeviceEvents, Endpoint, Flow, OutputProbe, Packet, Session, Watch,
};
mod routing;
pub use routing::{Route, Selection};

/// Nivel lineal de escucha y silencio, independientes entre sí.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    /// Ganancia entre 0 y 1.
    pub gain: f32,
    /// Silencio de la sesión, sin alterar el valor del fader.
    pub muted: bool,
}

impl Level {
    /// Sin atenuación adicional.
    pub const UNITY: Self = Self {
        gain: 1.0,
        muted: false,
    };

    /// Silencio reversible en esta etapa de la mezcla.
    pub const MUTE: Self = Self {
        gain: 1.0,
        muted: true,
    };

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

    pub(crate) fn restore_unchanged(self, last: Level, current: Level) -> Level {
        Level {
            gain: if current.gain == last.gain {
                self.gain
            } else {
                current.gain
            },
            muted: if current.muted == last.muted {
                self.muted
            } else {
                current.muted
            },
        }
    }
}

impl Packet<'_> {
    /// Ajusta solo la copia para grabación. Sin asignar memoria ni cambiar la escucha.
    /// Falla en silencio ante ganancia inválida o un paquete sin datos.
    pub fn recording_frames(&self, level: Level) -> impl Iterator<Item = [i16; 2]> + '_ {
        let enabled = !level.muted && (0.0..=1.0).contains(&level.gain);
        let source = self.samples.filter(|_| enabled);
        (0..self.frames as usize).map(move |i| {
            source.and_then(|s| s.get(i)).map_or([0, 0], |pair| {
                pair.map(|v| (f32::from(v) * level.gain).round() as i16)
            })
        })
    }
}

#[cfg(test)]
mod tests;
