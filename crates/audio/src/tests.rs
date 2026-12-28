use super::*;

fn gain(gain: f32) -> Level {
    Level { gain, muted: false }
}

#[test]
fn mix_starts_from_base_and_preserves_mute() {
    let base = gain(0.8);
    let app = gain(0.5);
    let channel = gain(0.25);
    assert_eq!(base.mix(app, channel), Some(gain(0.1)));
    assert_eq!(base.mix(app, Level::UNITY), Some(gain(0.4)));
    assert!(base.mix(Level::MUTE, channel).unwrap().muted);
    assert!(base.mix(app, Level::MUTE).unwrap().muted);
    assert!(Level::MUTE.mix(app, channel).unwrap().muted);
}

#[test]
fn invalid_levels_cannot_reach_windows() {
    for invalid in [-0.1, 1.01, f32::INFINITY, f32::NAN] {
        assert_eq!(Level::UNITY.mix(gain(invalid), Level::UNITY), None);
        assert_eq!(gain(invalid).mix(Level::UNITY, Level::MUTE), None);
    }
}

#[test]
fn restore_does_not_undo_external_changes() {
    let base = gain(0.8);
    let last = Level {
        gain: 0.2,
        muted: true,
    };
    let user = Level {
        gain: 0.6,
        muted: true,
    };
    assert_eq!(base.restore_unchanged(last, user), gain(0.6));
    assert_eq!(base.restore_unchanged(last, last), base);
    assert_eq!(
        base.restore_unchanged(gain(0.2), last),
        Level {
            gain: 0.8,
            muted: true
        }
    );
}

#[test]
fn recording_never_modifies_input() {
    let data = [[i16::MIN, i16::MAX], [-30, 12]];
    let packet = Packet {
        samples: Some(&data),
        frames: 2,
        position: 0,
        qpc: Some(0),
        discontinuity: false,
    };
    assert!(
        packet
            .recording_frames(gain(0.5))
            .eq([[-16384, 16384], [-15, 6]])
    );
    assert!(packet.recording_frames(Level::MUTE).eq([[0, 0]; 2]));
    assert!(packet.recording_frames(gain(f32::NAN)).eq([[0, 0]; 2]));
    assert!(packet.recording_frames(Level::UNITY).eq(data));
}

#[test]
fn explicit_silence_keeps_duration() {
    let packet = Packet {
        samples: None,
        frames: 480,
        position: 0,
        qpc: Some(0),
        discontinuity: false,
    };
    assert!(packet.recording_frames(Level::UNITY).eq([[0, 0]; 480]));
}
