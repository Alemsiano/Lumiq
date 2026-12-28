use super::*;
use lumiq_audio::Packet;

fn synthetic(a: f64, b: f64) -> Reading {
    let mut window = Window::default();
    let chunk: [[i16; 2]; 480] = std::array::from_fn(|i| {
        let phase = i as f64 * std::f64::consts::TAU / 96.0;
        let value = (a * phase.sin() + b * (2.0 * phase).sin()).round() as i16;
        [value, -value]
    });
    for i in 0..50 {
        window.add(Packet {
            samples: Some(&chunk),
            frames: 480,
            position: 0,
            qpc: Some(i * 100_000),
            discontinuity: false,
        });
    }
    window.finish()
}

fn control() -> [[Reading; 2]; 6] {
    let mut r = [[synthetic(1000.0, 0.0), synthetic(0.0, 1000.0)]; 6];
    r[1][0] = synthetic(500.0, 0.0);
    r[2][0] = synthetic(0.0, 0.0);
    r[3][0] = r[2][0];
    r
}

#[test]
fn post_volume_capture_with_constant_device_position() {
    let r = control();
    verify(&r).unwrap();
    assert!((db(r[1][0].tone[0] / r[0][0].tone[0]) + 6.0206).abs() < 0.01);
    assert_eq!(r[2][0].rms, 0.0);
}

#[test]
fn valid_pre_volume_route_also_counts_as_isolated() {
    let r = control();
    verify(&[r[0]; 6]).unwrap();
}

#[test]
fn missing_frames_and_silent_references_never_pass() {
    let mut r = control();
    assert!(verify(&r[..5]).is_err());
    r[0][0] = r[2][0];
    assert!(verify(&r).is_err());
    r[0][0] = r[5][0];
    r[2][0].frames -= 1;
    assert!(verify(&r).is_err());
}

#[test]
fn cross_talk_in_either_direction_is_rejected() {
    let mut r = control();
    r[3][0] = synthetic(0.0, 20.0);
    assert!(verify(&r).is_err());
    r[3][0] = r[2][0];
    r[3][1] = synthetic(20.0, 1000.0);
    assert!(verify(&r).is_err());
}

#[test]
fn reference_drift_or_broken_restore_fails() {
    let mut r = control();
    r[1][1] = synthetic(0.0, 800.0);
    assert!(verify(&r).is_err());
    r[1][1] = r[0][1];
    r[4][0] = r[2][0];
    assert!(verify(&r).is_err());
}

#[test]
fn detects_clock_errors_and_packet_loss_separately() {
    let mut w = Window::default();
    for (t, d) in [
        (Some(0), false),
        (Some(200_000), false),
        (None, false),
        (Some(400_000), true),
    ] {
        w.add(Packet {
            samples: None,
            frames: 480,
            position: 0,
            qpc: t,
            discontinuity: d,
        });
    }
    let r = w.finish();
    assert_eq!((r.gaps, r.errors, r.frames), (2, 1, 1920));
    assert!(!r.valid());
}

#[test]
fn leakage_does_not_cancel_across_windows() {
    let mut w = Window::default();
    for i in 0..50 {
        let data: [[i16; 2]; 480] = std::array::from_fn(|j| {
            let sign = if i < 25 { 1.0 } else { -1.0 };
            [(sign * 100.0 * (j as f64 * std::f64::consts::TAU / 48.0).sin()).round() as i16; 2]
        });
        w.add(Packet {
            samples: Some(&data),
            frames: 480,
            position: 0,
            qpc: Some(i * 100_000),
            discontinuity: false,
        });
    }
    assert!(!w.finish().isolated(0, [0.02; 2]));
}
