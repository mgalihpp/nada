//! Desktop shortcuts from the PRD, as a pure key-to-action table. Shortcuts are off while typing,
//! except Esc and Ctrl/Cmd+K.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyInput {
    /// `KeyboardEvent.key`, e.g. `" "`, `"ArrowLeft"`, `"k"`, `"?"`.
    pub key: String,
    pub shift: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub in_text_field: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    TogglePlay,
    Search,
    SeekBy(i32),
    Next,
    Previous,
    VolumeBy(i32),
    Mute,
    Shuffle,
    Repeat,
    Like,
    Queue,
    Lyrics,
    FullPlayer,
    Escape,
    Shortcuts,
}

/// Seek step for the arrow keys, ms.
pub const SEEK_STEP_MS: i32 = 5_000;
/// Volume step for the arrow keys, percent.
pub const VOLUME_STEP: i32 = 10;

pub fn action(k: &KeyInput) -> Option<Hotkey> {
    let command = k.ctrl || k.meta;
    if command && !k.alt && k.key.eq_ignore_ascii_case("k") {
        return Some(Hotkey::Search);
    }
    if k.key == "Escape" {
        return Some(Hotkey::Escape);
    }
    if k.in_text_field || command || k.alt {
        return None;
    }
    let key = k.key.as_str();
    Some(match key {
        " " | "Spacebar" => Hotkey::TogglePlay,
        "ArrowLeft" if k.shift => Hotkey::Previous,
        "ArrowRight" if k.shift => Hotkey::Next,
        "ArrowLeft" => Hotkey::SeekBy(-SEEK_STEP_MS),
        "ArrowRight" => Hotkey::SeekBy(SEEK_STEP_MS),
        "ArrowUp" => Hotkey::VolumeBy(VOLUME_STEP),
        "ArrowDown" => Hotkey::VolumeBy(-VOLUME_STEP),
        "?" => Hotkey::Shortcuts,
        _ if key.len() == 1 => match key.to_ascii_lowercase().as_str() {
            "m" => Hotkey::Mute,
            "s" => Hotkey::Shuffle,
            "r" => Hotkey::Repeat,
            "l" => Hotkey::Like,
            "q" => Hotkey::Queue,
            "y" => Hotkey::Lyrics,
            "f" => Hotkey::FullPlayer,
            "/" if k.shift => Hotkey::Shortcuts,
            _ => return None,
        },
        _ => return None,
    })
}

/// Rows of the "?" dialog, in the PRD's order.
pub const TABLE: &[(&str, &str)] = &[
    ("Spasi", "Putar / jeda"),
    ("Ctrl K", "Fokus ke kotak cari"),
    ("Shift →", "Lagu berikutnya"),
    ("Shift ←", "Lagu sebelumnya"),
    ("→ ←", "Maju / mundur 5 detik"),
    ("↑ ↓", "Volume naik / turun"),
    ("M", "Bisukan"),
    ("L", "Simpan ke Lagu disukai"),
    ("S", "Acak"),
    ("R", "Ulangi: mati, semua, satu"),
    ("Q", "Buka panel antrean"),
    ("Y", "Buka lirik"),
    ("F", "Layar penuh"),
    ("Esc", "Tutup menu, dialog, layar penuh"),
    ("?", "Tampilkan semua pintasan"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str) -> KeyInput {
        KeyInput { key: k.into(), ..Default::default() }
    }

    #[test]
    fn maps_the_prd_table() {
        assert_eq!(action(&key(" ")), Some(Hotkey::TogglePlay));
        assert_eq!(action(&key("ArrowLeft")), Some(Hotkey::SeekBy(-5000)));
        assert_eq!(action(&KeyInput { shift: true, ..key("ArrowRight") }), Some(Hotkey::Next));
        assert_eq!(action(&KeyInput { shift: true, ..key("ArrowLeft") }), Some(Hotkey::Previous));
        assert_eq!(action(&key("ArrowUp")), Some(Hotkey::VolumeBy(10)));
        assert_eq!(action(&key("M")), Some(Hotkey::Mute));
        assert_eq!(action(&key("s")), Some(Hotkey::Shuffle));
        assert_eq!(action(&key("r")), Some(Hotkey::Repeat));
        assert_eq!(action(&key("l")), Some(Hotkey::Like));
        assert_eq!(action(&key("q")), Some(Hotkey::Queue));
        assert_eq!(action(&key("y")), Some(Hotkey::Lyrics));
        assert_eq!(action(&key("f")), Some(Hotkey::FullPlayer));
        assert_eq!(action(&KeyInput { shift: true, ..key("?") }), Some(Hotkey::Shortcuts));
        assert_eq!(action(&key("Escape")), Some(Hotkey::Escape));
        assert_eq!(action(&KeyInput { ctrl: true, ..key("k") }), Some(Hotkey::Search));
        assert_eq!(action(&KeyInput { meta: true, ..key("K") }), Some(Hotkey::Search));
    }

    #[test]
    fn typing_disables_everything_but_escape_and_search() {
        let typing = |k: &str| KeyInput { in_text_field: true, ..key(k) };
        assert_eq!(action(&typing(" ")), None);
        assert_eq!(action(&typing("m")), None);
        assert_eq!(action(&typing("ArrowLeft")), None);
        assert_eq!(action(&typing("Escape")), Some(Hotkey::Escape));
        assert_eq!(action(&KeyInput { ctrl: true, ..typing("k") }), Some(Hotkey::Search));
    }

    #[test]
    fn browser_shortcuts_pass_through() {
        assert_eq!(action(&KeyInput { ctrl: true, ..key("r") }), None, "Ctrl+R reloads");
        assert_eq!(action(&KeyInput { meta: true, ..key("l") }), None);
        assert_eq!(action(&key("x")), None);
        assert_eq!(action(&key("Tab")), None);
    }
}
