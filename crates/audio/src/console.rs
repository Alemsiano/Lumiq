//! En la utilidad de consola se coordina Ctrl+C con la restauración del volumen.
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows::core::BOOL;

static CANCEL: AtomicBool = AtomicBool::new(false);

extern "system" fn interrupt(signal: u32) -> BOOL {
    let handled = matches!(signal, CTRL_C_EVENT | CTRL_BREAK_EVENT);
    if handled {
        CANCEL.store(true, Ordering::Relaxed);
    }
    BOOL::from(handled)
}

pub struct Control;
impl Control {
    pub fn install() -> windows::core::Result<Self> {
        // SAFETY: rutina de proceso con ABI del sistema. El único estado que comparte
        // con el hilo de audio es un indicador atómico de vida estática.
        unsafe {
            SetConsoleCtrlHandler(Some(interrupt), true)?;
        }
        Ok(Self)
    }

    pub fn cancelled(&self) -> bool {
        CANCEL.load(Ordering::Relaxed)
    }
}
impl Drop for Control {
    fn drop(&mut self) {
        // SAFETY: desregistra la misma rutina estática en la salida normal de la utilidad.
        unsafe {
            let _ = SetConsoleCtrlHandler(Some(interrupt), false);
        }
    }
}
