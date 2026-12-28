//! Reglas locales por ruta exacta de ejecutable. No autorizan la captura.
use crate::Result;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    str::FromStr,
};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Channel {
    Game,
    Chat,
    Media,
    Aux,
}

impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Game => "juego",
            Self::Chat => "chat",
            Self::Media => "multimedia",
            Self::Aux => "auxiliar",
        }
    }
}
impl FromStr for Channel {
    type Err = &'static str;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "juego" => Ok(Self::Game),
            "chat" => Ok(Self::Chat),
            "multimedia" => Ok(Self::Media),
            "auxiliar" => Ok(Self::Aux),
            _ => Err("Canal de reproducción no válido"),
        }
    }
}

#[derive(Default)]
pub struct Rules(BTreeMap<PathBuf, Channel>);

pub fn folder() -> Result<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Falta LOCALAPPDATA")?);
    if !root.is_absolute() {
        return Err("Se requiere una carpeta local absoluta".into());
    }
    Ok(root.join("Lumiq"))
}

pub fn lock(dir: &Path, name: &str) -> Result<fs::File> {
    fs::create_dir_all(dir)?;
    // El SO libera el bloqueo incluso si termina la utilidad abruptamente.
    Ok(OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join(name))?)
}

fn validate(path: &Path) -> Result<&str> {
    let text = path.to_str().ok_or("Se requiere una ruta Unicode")?;
    if !path.is_absolute() || text.chars().any(char::is_control) {
        return Err("Ruta de aplicación no válida".into());
    }
    Ok(text)
}

const FILE: &str = "canales.tsv";

#[cfg(test)]
mod tests;

impl Rules {
    pub fn get(&self, path: &Path) -> Option<Channel> {
        self.0.get(path).copied()
    }

    pub fn load(dir: &Path) -> Result<Self> {
        let text = match fs::read_to_string(dir.join(FILE)) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let mut data = Self::default();
        for row in text.lines() {
            let (name, exe) = row.split_once('\t').ok_or("Regla incompleta")?;
            let path = PathBuf::from(exe);
            validate(&path)?;
            if data.0.insert(path, name.parse()?).is_some() {
                return Err("Asignaciones duplicadas. Se conserva el archivo existente".into());
            }
        }
        Ok(data)
    }

    pub fn assign(dir: &Path, exe: &Path, channel: Option<Channel>) -> Result<()> {
        validate(exe)?;
        let _lock = lock(dir, "canales.lock")?;
        let mut data = Self::load(dir)?;
        match channel {
            Some(c) => {
                data.0.insert(exe.to_owned(), c);
            }
            None => {
                data.0.remove(exe);
            }
        }
        let mut text = String::new();
        for (path, c) in &data.0 {
            text.push_str(c.name());
            text.push('\t');
            text.push_str(validate(path)?);
            text.push('\n');
        }
        let tmp = dir.join(format!("canales-{}.tmp", std::process::id()));
        let mut file = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, dir.join(FILE))?;
        Ok(())
    }
}
