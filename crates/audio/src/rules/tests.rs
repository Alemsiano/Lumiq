use super::*;

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lumiq-rules-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        for name in [FILE, "canales.lock"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn assignments_survive_restart_and_are_bound_to_the_whole_path() {
    let dir = Scratch::new("reload");
    let a = dir.0.join("juegos").join("sesión.exe");
    let b = dir.0.join("chat").join("sesión.exe");
    Rules::assign(&dir.0, &a, Some(Channel::Game)).unwrap();
    assert_eq!(Rules::load(&dir.0).unwrap().get(&b), None);
    Rules::assign(&dir.0, &b, Some(Channel::Chat)).unwrap();
    Rules::assign(&dir.0, &a, Some(Channel::Media)).unwrap();
    let loaded = Rules::load(&dir.0).unwrap();
    assert_eq!(loaded.get(&a), Some(Channel::Media));
    assert_eq!(loaded.get(&b), Some(Channel::Chat));
    Rules::assign(&dir.0, &a, None).unwrap();
    assert_eq!(Rules::load(&dir.0).unwrap().get(&a), None);
    assert_eq!(Rules::load(&dir.0).unwrap().get(&b), Some(Channel::Chat));
}

#[test]
fn assignment_writers_cannot_overwrite_conflicting_edits() {
    let dir = Scratch::new("lock");
    let lockfile = lock(&dir.0, "canales.lock").unwrap();
    let app = dir.0.join("source.exe");
    assert!(Rules::assign(&dir.0, &app, Some(Channel::Aux)).is_err());
    drop(lockfile);
    assert!(Rules::assign(&dir.0, &app, Some(Channel::Aux)).is_ok());
}

#[test]
fn invalid_data_is_never_silently_replaced() {
    let dir = Scratch::new("broken");
    let path = dir.0.join(FILE);
    fs::write(&path, "invalid").unwrap();
    assert!(Rules::assign(&dir.0, &dir.0.join("source.exe"), Some(Channel::Game)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "invalid");
    assert!("micrófono".parse::<Channel>().is_err());
    assert!(validate(Path::new("relative.exe")).is_err());
    assert!(validate(&dir.0.join("line\nbreak.exe")).is_err());
}
