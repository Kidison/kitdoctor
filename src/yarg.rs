//! Reads drum note bindings from YARG's `profiles/bindings.json`. Never writes to it.

use crate::model::{Lane, Settings};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// YARG accepts any velocity from 1 up when a control has no `PressPoint`.
const DEFAULT_THRESHOLD: u8 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    pub lane: Lane,
    /// Set only when the profile overrides YARG's default.
    pub vel_threshold: Option<u8>,
}

/// The MIDI drum bindings of one profile in one drum mode.
#[derive(Clone, Debug, PartialEq)]
pub struct DrumMap {
    pub profile: String,
    pub mode: &'static str,
    pub notes: BTreeMap<u8, Bound>,
    /// Notes bound to more than one lane. KitDoctor keeps only the first.
    pub clashes: Vec<u8>,
}

/// YARG action names and the lanes they play.
type Actions = &'static [(&'static str, Lane)];
const FOUR_LANE: Actions = &[
    ("Drums.Kick", Lane::Kick),
    ("FourDrums.RedPad", Lane::Red),
    ("FourDrums.YellowPad", Lane::YellowTom),
    ("FourDrums.BluePad", Lane::BlueTom),
    ("FourDrums.GreenPad", Lane::GreenTom),
    ("FourDrums.YellowCymbal", Lane::YellowCym),
    ("FourDrums.BlueCymbal", Lane::BlueCym),
    ("FourDrums.GreenCymbal", Lane::GreenCym),
];
const FIVE_LANE: Actions = &[
    ("Drums.Kick", Lane::Kick),
    ("FiveDrums.RedPad", Lane::Red),
    ("FiveDrums.YellowCymbal", Lane::YellowCym),
    ("FiveDrums.BluePad", Lane::BlueTom),
    ("FiveDrums.OrangeCymbal", Lane::Orange),
    ("FiveDrums.GreenPad", Lane::GreenTom),
];
const MODES: [(&str, &str, Actions); 2] = [
    ("FourLaneDrums", "4-lane drums", FOUR_LANE),
    ("FiveLaneDrums", "5-lane drums", FIVE_LANE),
];

/// Where YARG keeps its profiles, if that folder exists on this computer.
pub fn profiles_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r"AppData\LocalLow\YARC\YARG");
    #[cfg(target_os = "macos")]
    let root =
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/com.YARC.YARG");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let root = PathBuf::from(std::env::var_os("HOME")?).join(".config/unity3d/YARC/YARG");
    ["release", "nightly"]
        .iter()
        .map(|build| root.join(build).join("profiles"))
        .find(|dir| dir.is_dir())
}

/// Load every usable drum map. Profile names come from `profiles.json` beside the bindings.
pub fn load(path: &Path) -> Result<Vec<DrumMap>, String> {
    // Both files sit together, so accept either one.
    let path = if path.file_name().is_some_and(|n| n == "profiles.json") {
        path.with_file_name("bindings.json")
    } else {
        path.to_owned()
    };
    let bindings = std::fs::read_to_string(&path)
        .map_err(|e| format!("Couldn't open {}. {e}", path.display()))?;
    let profiles = std::fs::read_to_string(path.with_file_name("profiles.json")).ok();
    parse(&bindings, profiles.as_deref())
}

fn json(text: &str) -> Result<Value, serde_json::Error> {
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
}

fn parse(bindings: &str, profiles: Option<&str>) -> Result<Vec<DrumMap>, String> {
    let root = json(bindings).map_err(|e| format!("Couldn't read the YARG bindings. {e}"))?;
    let all = root["Profiles"].as_object().ok_or(
        "This isn't a YARG bindings file. Choose bindings.json in YARG's profiles folder.",
    )?;
    let names = profiles.and_then(|p| json(p).ok()).unwrap_or_default();
    let name_of = |id: &str| {
        names
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["Id"].as_str() == Some(id))
            .and_then(|p| p["Name"].as_str())
            .filter(|n| !n.trim().is_empty())
            .map_or_else(
                || format!("Profile {}", id.chars().take(8).collect::<String>()),
                str::to_owned,
            )
    };
    let mut maps = vec![];
    for (id, profile) in all {
        for (key, mode, lanes) in MODES {
            let bound = &profile["ModeMappings"][key]["Bindings"];
            let mut map = DrumMap {
                profile: name_of(id),
                mode,
                notes: BTreeMap::new(),
                clashes: vec![],
            };
            for &(action, lane) in lanes {
                for control in bound[action]["Controls"].as_array().into_iter().flatten() {
                    let Some(note) = control["ControlPath"].as_str().and_then(midi_note) else {
                        continue; // keyboard or gamepad
                    };
                    let vel_threshold = control["Parameters"]["PressPoint"]
                        .as_str()
                        .and_then(velocity);
                    match map.notes.get(&note) {
                        Some(b) if b.lane != lane => {
                            if !map.clashes.contains(&note) {
                                map.clashes.push(note);
                            }
                        }
                        Some(_) => {}
                        None => {
                            map.notes.insert(
                                note,
                                Bound {
                                    lane,
                                    vel_threshold,
                                },
                            );
                        }
                    }
                }
            }
            if !map.notes.is_empty() {
                maps.push(map);
            }
        }
    }
    if maps.is_empty() {
        return Err("No MIDI drum notes in this YARG file. Bind your kit to a 4-lane or 5-lane drum profile in YARG first.".into());
    }
    Ok(maps)
}

/// `/<MidiDevice>/note036` is MIDI note 36.
fn midi_note(path: &str) -> Option<u8> {
    let (device, control) = path.rsplit_once('/')?;
    if !device.contains("Midi") {
        return None;
    }
    control
        .strip_prefix("note")?
        .parse()
        .ok()
        .filter(|n| *n <= 127)
}

/// YARG stores velocity / 127, using the system's decimal separator.
fn velocity(press_point: &str) -> Option<u8> {
    let p: f32 = press_point.replace(',', ".").parse().ok()?;
    p.is_finite()
        .then(|| (p * 127.).round().clamp(0., 127.) as u8)
}

impl DrumMap {
    /// Replace the lanes and thresholds. Notes missing from the profile do nothing in YARG,
    /// so they become unbound. Labels stay.
    pub fn apply(&self, settings: &mut Settings) {
        for note in settings.notes.values_mut() {
            note.lane = None;
            note.vel_threshold = None;
        }
        for (&n, bound) in &self.notes {
            let note = settings.notes.entry(n).or_default();
            note.lane = Some(bound.lane);
            note.vel_threshold = bound.vel_threshold;
        }
        settings.game_vel_threshold = DEFAULT_THRESHOLD;
        settings.bindings_confirmed = self.clashes.is_empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BINDINGS: &str = r#"{"Version":2,"Profiles":{"abc":{"Devices":[],"ModeMappings":{
        "FourLaneDrums":{"Bindings":{
            "FourDrums.RedPad":{"Controls":[
                {"DeviceIndex":0,"ControlPath":"/<Keyboard>/z"},
                {"DeviceIndex":1,"ControlPath":"/<MidiDevice>/note002"},
                {"DeviceIndex":1,"ControlPath":"/<MidiDevice>/note200"}]},
            "FourDrums.YellowPad":{"Controls":[{"DeviceIndex":1,"ControlPath":"/<MidiDevice>/note004"}]},
            "FourDrums.YellowCymbal":{"Controls":[
                {"DeviceIndex":1,"ControlPath":"/<MidiDevice>/note044","Parameters":{"PressPoint":"0.4566929"}},
                {"DeviceIndex":1,"ControlPath":"/<MidiDevice>/note014","Parameters":{"PressPoint":"0,07874016"}}]},
            "Drums.Kick":{"Controls":[{"DeviceIndex":1,"ControlPath":"/<MidiDevice>/note001"}]}}},
        "FiveLaneDrums":{"Bindings":{
            "FiveDrums.RedPad":{"Controls":[{"DeviceIndex":0,"ControlPath":"/<Keyboard>/z"}]}}}}}}}"#;

    #[test]
    fn reads_lanes_and_thresholds() {
        let maps = parse(
            &format!("\u{feff}{BINDINGS}"),
            Some(r#"[{"Id":"abc","Name":"Me"}]"#),
        )
        .unwrap();
        assert_eq!(maps.len(), 1); // keyboard-only modes are skipped
        assert_eq!(
            (maps[0].profile.as_str(), maps[0].mode),
            ("Me", "4-lane drums")
        );
        let got: Vec<_> = maps[0]
            .notes
            .iter()
            .map(|(n, b)| (*n, b.lane, b.vel_threshold))
            .collect();
        assert_eq!(
            got,
            [
                (1, Lane::Kick, None),
                (2, Lane::Red, None),
                (4, Lane::YellowTom, None),
                (14, Lane::YellowCym, Some(10)),
                (44, Lane::YellowCym, Some(58)),
            ]
        );
    }

    #[test]
    fn apply_replaces_bindings_and_keeps_labels() {
        let mut s = Settings {
            game_vel_threshold: 40,
            ..Default::default()
        };
        s.observe_note(38);
        s.notes.get_mut(&38).unwrap().vel_threshold = Some(9);
        s.notes.entry(2).or_default().label = "My snare".into();
        parse(BINDINGS, None).unwrap()[0].apply(&mut s);
        assert!(s.bindings_confirmed);
        assert_eq!((s.lane_of(38), s.threshold_of(38)), (None, 1));
        assert_eq!((s.lane_of(2), s.threshold_of(2)), (Some(Lane::Red), 1));
        assert_eq!(s.label_of(2), "My snare (2)");
        assert_eq!(s.threshold_of(44), 58);
    }

    #[test]
    fn note_in_two_lanes_needs_review() {
        let text = BINDINGS.replace("note004", "note002");
        let maps = parse(&text, None).unwrap();
        assert_eq!(maps[0].clashes, [2]);
        assert_eq!(maps[0].notes[&2].lane, Lane::Red);
        let mut s = Settings::default();
        maps[0].apply(&mut s);
        assert!(!s.bindings_confirmed);
    }

    #[test]
    fn rejects_other_files() {
        for text in ["", "[]", "{}", r#"{"Profiles":{}}"#] {
            assert!(parse(text, None).is_err(), "{text}");
        }
        assert!(parse(&BINDINGS.replace("MidiDevice", "Keyboard"), None).is_err());
    }
}
