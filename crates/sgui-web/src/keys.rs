//! The ONE keymap table. Hotkey handling (`app::install_hotkeys`), the `?` overlay (`help.rs`), the glossary hint
//! and the header button tooltips all read it; nothing else may hard-code a key.
use crate::ctx::Mode;
use std::sync::OnceLock;

/// Everything a hotkey can do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Mode(Mode),
    Back,
    Forward,
    Search,
    Ask,
    CopyId,
    Help,
    Glossary,
    Fullscreen,
    ResetGraph,
    Escape,
}

impl Action {
    /// Stable name (`data-action` in the overlay).
    pub fn name(self) -> String {
        match self {
            Action::Mode(m) => format!("mode-{}", m.as_str()),
            Action::Back => "back".into(),
            Action::Forward => "forward".into(),
            Action::Search => "search".into(),
            Action::Ask => "ask".into(),
            Action::CopyId => "copy-id".into(),
            Action::Help => "help".into(),
            Action::Glossary => "glossary".into(),
            Action::Fullscreen => "fullscreen".into(),
            Action::ResetGraph => "reset-graph".into(),
            Action::Escape => "escape".into(),
        }
    }
}

/// Modifier rule of a chord (Shift is never part of it: it only matters for the produced `key`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mods {
    None,
    /// Ctrl without Cmd/Alt.
    Ctrl,
    /// Ctrl or Cmd, without Alt.
    Primary,
    /// Alt without Ctrl/Cmd.
    Alt,
}

/// A keyboard event reduced to what matching needs (so matching has no DOM dependency).
pub struct KeyInput {
    pub key: String,
    pub code: String,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
}

pub struct Chord {
    /// `KeyboardEvent.key`, compared case-insensitively.
    key: String,
    /// Physical codes that also match (digits: `Digit1`, `Numpad1`), only without Shift.
    codes: Vec<String>,
    mods: Mods,
    /// Fires while typing in a text field (otherwise plain keys belong to the field).
    pub in_text: bool,
    pub label: String,
}

impl Chord {
    fn new(key: &str, mods: Mods, in_text: bool, label: &str) -> Chord {
        Chord {
            key: key.to_owned(),
            codes: vec![],
            mods,
            in_text,
            label: label.to_owned(),
        }
    }
    fn matches(&self, e: &KeyInput) -> bool {
        let mods_ok = match self.mods {
            Mods::None => !(e.ctrl || e.meta || e.alt),
            Mods::Ctrl => e.ctrl && !e.meta && !e.alt,
            Mods::Primary => (e.ctrl || e.meta) && !e.alt,
            Mods::Alt => e.alt && !e.ctrl && !e.meta,
        };
        // Plain letters are lower-case keys: Shift+C is not `c`.
        let letter = self.mods == Mods::None && self.key.chars().all(|c| c.is_ascii_alphabetic());
        mods_ok
            && !(letter && e.shift)
            && (e.key.eq_ignore_ascii_case(&self.key) || (!e.shift && self.codes.contains(&e.code)))
    }
}

pub struct Binding {
    pub action: Action,
    pub chords: Vec<Chord>,
    pub desc: String,
}

impl Binding {
    /// Display text of all chords, e.g. `Alt+Left / [`.
    pub fn label(&self) -> String {
        self.chords
            .iter()
            .map(|c| c.label.as_str())
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

fn build() -> Vec<Binding> {
    let b = |action, chords: Vec<Chord>, desc: &str| Binding {
        action,
        chords,
        desc: desc.to_owned(),
    };
    let mut v: Vec<Binding> = Mode::ALL
        .iter()
        .map(|&m| {
            let d = m.key().to_string();
            let mut c = Chord::new(&d, Mods::None, false, &d);
            c.codes = vec![format!("Digit{d}"), format!("Numpad{d}")];
            b(Action::Mode(m), vec![c], &format!("{} mode", m.label()))
        })
        .collect();
    v.extend([
        b(
            Action::Back,
            vec![
                Chord::new("ArrowLeft", Mods::Alt, false, "Alt+Left"),
                Chord::new("[", Mods::None, false, "["),
            ],
            "Back to the previously selected node",
        ),
        b(
            Action::Forward,
            vec![
                Chord::new("ArrowRight", Mods::Alt, false, "Alt+Right"),
                Chord::new("]", Mods::None, false, "]"),
            ],
            "Forward to the next selected node",
        ),
        b(
            Action::Search,
            vec![
                Chord::new("k", Mods::Primary, true, "Ctrl+K / Cmd+K"),
                Chord::new("/", Mods::None, false, "/"),
            ],
            "Search nodes",
        ),
        b(
            Action::Ask,
            vec![Chord::new("j", Mods::Ctrl, true, "Ctrl+J")],
            "Focus the Ask (natural language filter) box",
        ),
        b(
            Action::CopyId,
            vec![Chord::new("c", Mods::None, false, "c")],
            "Copy the selected node id",
        ),
        b(
            Action::Fullscreen,
            vec![Chord::new("f", Mods::None, false, "f")],
            "Fullscreen: hide sidebars and bottom bar (again restores them)",
        ),
        b(
            Action::ResetGraph,
            vec![Chord::new("r", Mods::None, false, "r")],
            "Reset graph: clear filter, search, depth and paths (all nodes shown)",
        ),
        b(
            Action::Glossary,
            vec![Chord::new("g", Mods::None, false, "g")],
            "Glossary of node and edge types, how to use the UI",
        ),
        b(
            Action::Help,
            vec![Chord::new("?", Mods::None, false, "?")],
            "This list of shortcuts",
        ),
        b(
            Action::Escape,
            vec![Chord::new("Escape", Mods::None, true, "Esc")],
            "Close overlays and search, else clear the selection",
        ),
    ]);
    v
}

/// The table (built once).
pub fn bindings() -> &'static [Binding] {
    static T: OnceLock<Vec<Binding>> = OnceLock::new();
    T.get_or_init(build)
}

/// The binding and chord matching `e`.
pub fn find(e: &KeyInput) -> Option<(&'static Binding, &'static Chord)> {
    bindings()
        .iter()
        .find_map(|b| b.chords.iter().find(|c| c.matches(e)).map(|c| (b, c)))
}

/// Display text of the keys of `action` (for hints and tooltips).
pub fn label(action: Action) -> String {
    bindings()
        .iter()
        .find(|b| b.action == action)
        .map(Binding::label)
        .unwrap_or_default()
}
