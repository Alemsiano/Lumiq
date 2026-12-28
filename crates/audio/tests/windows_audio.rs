//! Integración optativa. Solo usa procesos propios y la salida predeterminada.
#[path = "../src/spectrum.rs"]
mod spectrum;

use lumiq_audio::{Audio, Capture, Session};
use spectrum::{Window, db};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const CLI: &str = env!("CARGO_BIN_EXE_lumiq-audio");
const SOURCE: &str = "LUMIQ_TEST_SOURCE_B";
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Helper(Child);
impl Drop for Helper {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

fn source_b(audio: &Audio) {
    let flag = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&flag);
    std::thread::spawn(move || {
        let _ = std::io::stdin().read(&mut [0]);
        stop.store(true, Ordering::Relaxed);
    });
    audio.probe_tone(true, &flag, || {}).unwrap();
}

fn wait_session<'a>(audio: &'a Audio, watch: &mut lumiq_audio::Watch<'_>, pid: u32) -> Session<'a> {
    let limit = Instant::now() + Duration::from_secs(3);
    while watch
        .changed(limit.saturating_duration_since(Instant::now()))
        .unwrap()
    {
        if let Some(s) = audio
            .sessions()
            .unwrap()
            .into_iter()
            .find(|s| s.key().0 == pid)
        {
            return s;
        }
        if Instant::now() >= limit {
            break;
        }
    }
    panic!("No se notificó el alta de una de las dos fuentes");
}

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let sub = self.0.join("Lumiq");
        for name in ["escucha.lock", "canales.lock", "canales.tsv"] {
            let _ = std::fs::remove_file(sub.join(name));
        }
        let _ = std::fs::remove_dir(&sub);
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[test]
#[ignore = "Requiere Windows 11 y emite dos tonos de prueba en la salida actual"]
fn windows_sessions() {
    let audio = Audio::new().unwrap();
    if std::env::var_os(SOURCE).is_some() {
        source_b(&audio);
        return;
    }
    let _serial = SERIAL.lock().unwrap();
    let path = std::env::temp_dir().join(format!("lumiq-integration-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    let dir = Folder(path);
    let mut watch = audio.subscribe().unwrap();
    let a = Helper(
        Command::new(CLI)
            .args(["--fuente-interna", "A"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let sa = wait_session(&audio, &mut watch, a.0.id());
    let b = Helper(
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "windows_sessions", "--nocapture"])
            .env(SOURCE, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let sb = wait_session(&audio, &mut watch, b.0.id());
    assert_ne!(sa.path(), sb.path());
    assert_ne!(sa.instance().unwrap(), sb.instance().unwrap());
    let start = [sa.level().unwrap(), sb.level().unwrap()];
    assert!(!start[0].muted && !start[1].muted);
    let (pid, birth) = sa.key();
    let id = format!("{pid}:{birth}");
    let command = || {
        let mut cmd = Command::new(CLI);
        cmd.env("LOCALAPPDATA", &dir.0);
        cmd
    };
    assert!(
        command()
            .args(["asignar", &id, "juego"])
            .status()
            .unwrap()
            .success()
    );
    println!("CAPTURA ACTIVA · Dos ejecutables sintéticos de prueba.");
    std::io::stdout().flush().unwrap();
    let mut streams = [sa.capture_tree().unwrap(), sb.capture_tree().unwrap()];
    let mut bins = [Window::default(), Window::default()];
    Capture::read_for(&mut streams, Duration::from_millis(200), |_, _| {}).unwrap();
    Capture::read_for(&mut streams, Duration::from_millis(650), |i, p| {
        bins[i].add(p)
    })
    .unwrap();
    let pair = bins.map(Window::finish);
    let refs = [pair[0].tone[0], pair[1].tone[1]];
    for (i, r) in pair.into_iter().enumerate() {
        println!(
            "Pista {i} · RMS {:.1} · pico {:.1} dBFS",
            db(r.rms),
            db(r.peak)
        );
        assert!(r.has_reference(i) && r.isolated(i, refs));
    }
    drop(streams);
    println!("Captura finalizada.");
    let mut adjust = Helper(
        command()
            .args(["ajustar", "juego", "silencio", "2"])
            .spawn()
            .unwrap(),
    );
    let limit = Instant::now() + Duration::from_secs(2);
    while !sa.level().unwrap().muted && Instant::now() < limit {
        watch.changed(Duration::from_millis(200)).unwrap();
    }
    assert!(sa.level().unwrap().muted);
    assert_eq!(sb.level().unwrap(), start[1]);
    // Un segundo proceso del mismo ejecutable se incorpora al grupo ya silenciado.
    let late = Helper(
        Command::new(CLI)
            .args(["--fuente-interna", "A"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let sl = wait_session(&audio, &mut watch, late.0.id());
    assert_eq!(sl.path(), sa.path());
    assert_ne!(sl.key(), sa.key());
    let limit = Instant::now() + Duration::from_secs(1);
    while !sl.level().unwrap().muted && Instant::now() < limit {
        watch.changed(Duration::from_millis(100)).unwrap();
    }
    assert!(sl.level().unwrap().muted);
    assert_eq!(sb.level().unwrap(), start[1]);
    assert!(adjust.0.wait().unwrap().success());
    assert_eq!(sl.level().unwrap(), start[0]);
    drop(late);
    assert_eq!([sa.level().unwrap(), sb.level().unwrap()], start);
    drop(a);
    assert!(
        sa.capture_tree().is_err(),
        "No se puede reutilizar una fuente finalizada"
    );
    drop(b);
}

fn tones(stream: &mut Capture<'_>) -> [f64; 2] {
    let stream = std::slice::from_mut(stream);
    Capture::read_for(stream, Duration::from_millis(180), |_, _| {}).unwrap();
    let mut window = Window::default();
    Capture::read_for(stream, Duration::from_millis(640), |_, p| window.add(p)).unwrap();
    let r = window.finish();
    println!(
        "500 Hz {:.1} dBFS · 1000 Hz {:.1} dBFS · {} cuadros · saltos {} · reloj {}",
        db(r.tone[0]),
        db(r.tone[1]),
        r.frames,
        r.gaps,
        r.errors
    );
    assert!(r.valid());
    r.tone
}

#[test]
#[ignore = "Requiere una salida activa. Captura un árbol temporal con padre e hijo audibles"]
fn windows_process_tree() {
    let _serial = SERIAL.lock().unwrap();
    let audio = Audio::new().unwrap();
    let mut watch = audio.subscribe().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let quit = stop.clone();
    let sender = std::thread::spawn(move || {
        Audio::new()
            .unwrap()
            .probe_tone(false, &quit, || {})
            .unwrap();
    });
    let parent = wait_session(&audio, &mut watch, std::process::id());
    println!("CAPTURA ACTIVA · Solo el proceso de prueba y sus descendientes.");
    let mut root = parent.capture_tree().unwrap();
    assert!(parent.capture_tree().is_err());
    let before = tones(&mut root);
    assert!(before[0] > 0.001 && before[1] < before[0] * 0.01);
    let child = Helper(
        Command::new(CLI)
            .args(["--fuente-interna", "B"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let child_session = wait_session(&audio, &mut watch, child.0.id());
    assert!(
        child_session.capture_tree().is_err(),
        "No sumar al hijo dos veces"
    );
    let both = tones(&mut root);
    assert!(db(both[0] / before[0]).abs() < 1.0 && both[1] > 0.001);
    drop(root);
    let mut only_child = child_session.capture_tree().unwrap();
    assert!(
        parent.capture_tree().is_err(),
        "El orden de apertura no cambia el solapamiento"
    );
    let isolated = tones(&mut only_child);
    assert!(isolated[0] < before[0] * 0.01 && db(isolated[1] / both[1]).abs() < 1.0);
    drop(child);
    let ended = Capture::read_for(
        std::slice::from_mut(&mut only_child),
        Duration::from_millis(200),
        |_, _| {},
    );
    assert!(ended.is_err());
    drop(only_child);
    let after = tones(&mut parent.capture_tree().unwrap());
    assert!(db(after[0] / before[0]).abs() < 1.0 && after[1] < both[1] * 0.01);
    stop.store(true, Ordering::Relaxed);
    sender.join().unwrap();
    println!("Captura finalizada. Sin doble asignación ni continuidad después del cierre.");
}
