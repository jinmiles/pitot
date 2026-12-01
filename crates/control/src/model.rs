//! What the Pitot window lists and knows, and where it opens. No UI here, so it is tested without a window.

use pitot_overlay::config::{self, Config, Spec};
use serde::Deserialize;

/// Every widget the window lists, one switch each: the overlay's registry, in its order. A widget's `name` is its
/// `[widgets.<name>]` table in `config.toml`, and its `label` the switch's text.
pub fn widgets() -> &'static [Spec] {
    config::widget_specs()
}

/// Whether each widget of [`widgets`] is enabled in `config`.
pub fn enabled(config: &Config) -> Vec<bool> {
    widgets()
        .iter()
        .map(|w| config.widget(w.name).is_some_and(|c| c.enabled))
        .collect()
}

/// A connected display as the window lists it, in Pitot's order (`pitot_overlay::platform::monitors`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// The monitor's own name, where Windows provides one.
    pub name: Option<String>,
    /// Physical pixels.
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

/// A row of the Display section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayRow {
    pub label: String,
    pub detail: String,
    /// What a click saves as `[general] monitor`: `None` for the primary display.
    pub choice: Option<usize>,
    /// The file's choice, highlighted.
    pub chosen: bool,
    /// Whether a click does anything: not for a saved display that is not connected.
    pub usable: bool,
}

/// How the window numbers the display at `index` of Pitot's order: from 1, as Windows numbers its displays, where
/// `config.toml` counts from 0.
pub fn display_number(index: usize) -> usize {
    index + 1
}

/// The Display section's rows: the primary display, which follows Windows' choice, then every connected display in
/// Pitot's order, then the saved display when it is not connected. The row of `saved` (`[general] monitor`) is
/// chosen.
pub fn display_rows(displays: &[Display], saved: Option<usize>) -> Vec<DisplayRow> {
    let primary = displays.iter().position(|d| d.primary);
    let mut rows = Vec::with_capacity(displays.len() + 2);
    rows.push(DisplayRow {
        label: "Primary display (follow Windows)".to_owned(),
        detail: primary.map_or_else(String::new, |index| {
            let mut now = format!("Now Display {}", display_number(index));
            if let Some(name) = &displays[index].name {
                now.push_str(&format!(" \u{b7} {name}"));
            }
            now
        }),
        choice: None,
        chosen: saved.is_none(),
        usable: true,
    });
    for (index, display) in displays.iter().enumerate() {
        let mut detail: Vec<String> = Vec::with_capacity(3);
        detail.extend(display.name.clone());
        detail.push(format!("{} \u{d7} {}", display.width, display.height));
        if display.primary {
            detail.push("Primary".to_owned());
        }
        rows.push(DisplayRow {
            label: format!("Display {}", display_number(index)),
            detail: detail.join(" \u{b7} "),
            choice: Some(index),
            chosen: saved == Some(index),
            usable: true,
        });
    }
    if let Some(index) = saved.filter(|&i| i >= displays.len()) {
        rows.push(DisplayRow {
            label: format!("Display {} (not connected)", display_number(index)),
            detail: "Using the primary display".to_owned(),
            choice: Some(index),
            chosen: true,
            usable: false,
        });
    }
    rows
}

/// How many widgets have a `monitor` of their own in `config`, enabled or not: choosing a display removes them.
pub fn own_displays(config: &Config) -> usize {
    config
        .widgets()
        .filter(|(_, widget)| widget.monitor.is_some())
        .count()
}

/// The note above the displays while `own` widgets have a display of their own.
pub fn own_displays_note(own: usize) -> Option<String> {
    match own {
        0 => None,
        1 => Some("1 widget has its own display. Choosing a display moves it too.".to_owned()),
        n => Some(format!(
            "{n} widgets have their own display. Choosing a display moves them too."
        )),
    }
}

/// Whether choosing `choice` changes the file, which holds `saved` and `own` widgets' own displays.
pub fn display_changes(choice: Option<usize>, saved: Option<usize>, own: usize) -> bool {
    choice != saved || own > 0
}

/// What a percent slider covers: the component library's slider moves between `min` and `max` in whole `step`s,
/// by pointer and by key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: u8,
    pub max: u8,
    pub step: u8,
}

/// `[general] background_opacity`: 0 to 100 in steps of 1.
pub const OPACITY: Range = Range {
    min: 0,
    max: config::MAX_BACKGROUND_OPACITY,
    step: 1,
};

/// `[general] text_size`: 70 to 150 in steps of 5.
pub const TEXT_SIZE: Range = Range {
    min: config::MIN_TEXT_SIZE,
    max: config::MAX_TEXT_SIZE,
    step: config::TEXT_SIZE_STEP,
};

/// The overlay as the window knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// No overlay answers.
    NotRunning,
    /// Asked to start; not answering yet.
    Starting,
    Running {
        hidden: bool,
        moving: bool,
    },
}

impl Overlay {
    /// One line for the window's header.
    pub fn status(self) -> &'static str {
        match self {
            Self::NotRunning => "Overlay not running",
            Self::Starting => "Starting the overlay",
            Self::Running { moving: true, .. } => "Moving widgets: drag them with the mouse",
            Self::Running { hidden: true, .. } => "Widgets hidden",
            Self::Running { .. } => "Overlay running",
        }
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running { .. })
    }
}

/// Pitot's version as the window shows it: the installed version when Pitot is installed, else the version it was
/// built as.
pub fn version_text(installed: Option<&str>) -> String {
    format!("v{}", installed.unwrap_or(env!("CARGO_PKG_VERSION")))
}

/// Shown next to the *Check for updates* switch at all times: what a check asks for, from where, and when (the
/// whole statement is in `docs/releases.md`, "What the update check sends").
pub const UPDATE_DISCLOSURE: &str =
    "Checks GitHub for new Pitot versions when this window opens. No personal data is sent.";

/// Updates as the window knows them, from its start to the installer taking over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// Run from a copy that is not installed (a build, a copied executable): there is nothing to update.
    NotInstalled,
    /// `[general] check_updates = false`: nothing is asked.
    Off,
    Checking,
    /// A newer release, being downloaded: `percent` from 0 to 100.
    Downloading {
        version: String,
        percent: u8,
    },
    /// A newer release, downloaded and verified: the button installs it.
    Ready {
        version: String,
    },
    UpToDate,
    /// The releases list no installable version.
    NoneFound,
    CheckFailed,
    DownloadFailed,
    /// The button was pressed: the overlay is quitting.
    Closing {
        version: String,
    },
    /// The installer takes over once this window closes.
    Installing {
        version: String,
    },
    InstallFailed,
}

impl Update {
    /// One quiet line below the switch about where updates are; `None` while the button says it all.
    pub fn line(&self) -> Option<String> {
        let line = match self {
            Self::NotInstalled => "Updates need the installed Pitot".to_owned(),
            Self::Off => "Not checking for updates".to_owned(),
            Self::Checking => "Checking for updates\u{2026}".to_owned(),
            Self::Downloading { version, percent } => {
                format!("Downloading v{version}\u{2026} {percent}%")
            }
            Self::Ready { .. } => return None,
            Self::UpToDate => "Up to date".to_owned(),
            Self::NoneFound => "No updates found".to_owned(),
            Self::CheckFailed => "Couldn't check for updates".to_owned(),
            Self::DownloadFailed => "Couldn't download the update".to_owned(),
            Self::Closing { .. } => "Closing the overlay\u{2026}".to_owned(),
            Self::Installing { version } => format!("Installing v{version}\u{2026}"),
            Self::InstallFailed => "Couldn't install the update".to_owned(),
        };
        Some(line)
    }

    /// The install button's label, while there is something to install.
    pub fn button(&self) -> Option<String> {
        match self {
            Self::Ready { version } => Some(format!("Update to v{version}")),
            _ => None,
        }
    }

    /// While the update is being installed: the overlay's quit must not close the window, and nothing else may
    /// start.
    pub fn installing(&self) -> bool {
        matches!(self, Self::Closing { .. } | Self::Installing { .. })
    }

    /// Whether a check may start now: not while one runs, nor once a release waits or installs.
    pub fn may_check(&self) -> bool {
        matches!(
            self,
            Self::Off
                | Self::UpToDate
                | Self::NoneFound
                | Self::CheckFailed
                | Self::DownloadFailed
                | Self::InstallFailed
        )
    }
}

/// Where the window opens: its top-left corner in screen coordinates, in the UI framework's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
}

impl Placement {
    /// Reads a placement file; anything unreadable means the default place.
    pub fn parse(text: &str) -> Option<Self> {
        toml::from_str::<Self>(text)
            .ok()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
    }

    /// The file's text.
    pub fn to_text(self) -> String {
        format!(
            "# Where the Pitot window opens, in screen pixels. Written when it closes.\nx = {:.0}\ny = {:.0}\n",
            self.x, self.y
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_matches_the_configuration() {
        let config = Config::default();
        let names: Vec<&str> = config.widgets().map(|(name, _)| name).collect();
        let listed: Vec<&str> = widgets().iter().map(|w| w.name).collect();
        assert_eq!(listed, names);
        let labels: Vec<&str> = widgets().iter().map(|w| w.label).take(3).collect();
        assert_eq!(labels, ["Status", "Input trace", "Relative"]);
    }

    #[test]
    fn enabled_follows_the_file() {
        let config =
            Config::parse("[widgets.fuel]\nenabled = false\n[widgets.wind]\nenabled = false\n")
                .expect("parses");
        let on = enabled(&config);
        assert_eq!(on.len(), widgets().len());
        for (widget, on) in widgets().iter().zip(on) {
            let expected = widget.enabled && !matches!(widget.name, "fuel" | "wind");
            assert_eq!(on, expected, "{}", widget.name);
        }
    }

    #[test]
    fn placements_round_trip_and_bad_files_are_ignored() {
        let placement = Placement {
            x: 5000.0,
            y: -120.0,
        };
        assert_eq!(Placement::parse(&placement.to_text()), Some(placement));
        assert_eq!(Placement::parse("x = 1\n"), None, "y missing");
        assert_eq!(Placement::parse("x = 1\ny = 2\nz = 3\n"), None);
        assert_eq!(Placement::parse("x = nan\ny = 2\n"), None);
        assert_eq!(
            Placement::parse("x = 10\ny = 20\n"),
            Some(Placement { x: 10.0, y: 20.0 }),
            "integers"
        );
    }

    #[test]
    fn the_sliders_cover_the_settings_ranges() {
        assert_eq!((OPACITY.min, OPACITY.max, OPACITY.step), (0, 100, 1));
        assert_eq!((TEXT_SIZE.min, TEXT_SIZE.max, TEXT_SIZE.step), (70, 150, 5));
        // The default text size sits on a step, so the slider shows it exactly.
        let defaults = config::Config::default();
        assert_eq!(
            (defaults.general.text_size - TEXT_SIZE.min) % TEXT_SIZE.step,
            0
        );
    }

    #[test]
    fn the_version_is_the_installed_one_when_there_is_one() {
        assert_eq!(version_text(Some("0.1.5-test.2")), "v0.1.5-test.2");
        assert_eq!(
            version_text(None),
            format!("v{}", env!("CARGO_PKG_VERSION")),
            "a copy that is not installed shows its build"
        );
    }

    #[test]
    fn each_update_state_says_one_quiet_thing() {
        let v = || "0.1.5".to_owned();
        assert_eq!(
            Update::NotInstalled.line().as_deref(),
            Some("Updates need the installed Pitot")
        );
        assert_eq!(Update::NotInstalled.button(), None);
        assert_eq!(
            Update::Downloading {
                version: v(),
                percent: 40
            }
            .line()
            .as_deref(),
            Some("Downloading v0.1.5\u{2026} 40%")
        );
        let ready = Update::Ready { version: v() };
        assert_eq!(ready.line(), None, "the button says it");
        assert_eq!(ready.button().as_deref(), Some("Update to v0.1.5"));
        assert_eq!(
            Update::CheckFailed.line().as_deref(),
            Some("Couldn't check for updates")
        );
        assert_eq!(
            Update::Installing { version: v() }.line().as_deref(),
            Some("Installing v0.1.5\u{2026}")
        );
        for state in [
            Update::Checking,
            Update::UpToDate,
            Update::Closing { version: v() },
            Update::InstallFailed,
        ] {
            assert!(state.line().is_some(), "{state:?}");
            assert_eq!(state.button(), None, "{state:?}");
        }
    }

    #[test]
    fn checks_and_installs_do_not_overlap() {
        let v = || "0.1.5".to_owned();
        assert!(Update::Closing { version: v() }.installing());
        assert!(Update::Installing { version: v() }.installing());
        assert!(!Update::Ready { version: v() }.installing());
        for idle in [
            Update::Off,
            Update::UpToDate,
            Update::NoneFound,
            Update::CheckFailed,
            Update::DownloadFailed,
            Update::InstallFailed,
        ] {
            assert!(idle.may_check(), "{idle:?}");
        }
        for busy in [
            Update::NotInstalled,
            Update::Checking,
            Update::Downloading {
                version: v(),
                percent: 0,
            },
            Update::Ready { version: v() },
            Update::Closing { version: v() },
            Update::Installing { version: v() },
        ] {
            assert!(!busy.may_check(), "{busy:?}");
        }
    }

    /// The lab PC's displays: three monitors and a virtual one, the primary leftmost.
    fn lab_displays() -> Vec<Display> {
        let display = |name: Option<&str>, width, height, primary| Display {
            name: name.map(str::to_owned),
            width,
            height,
            primary,
        };
        vec![
            display(Some("DELL P2419H"), 1920, 1080, true),
            display(Some("DELL P2419H"), 1920, 1080, false),
            display(None, 1080, 1920, false),
            display(Some("Parsec Virtual Display"), 1920, 1080, false),
        ]
    }

    #[test]
    fn the_display_section_lists_every_display_and_the_choice() {
        let displays = lab_displays();
        let rows = display_rows(&displays, None);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Primary display (follow Windows)",
                "Display 1",
                "Display 2",
                "Display 3",
                "Display 4"
            ]
        );
        assert_eq!(rows[0].detail, "Now Display 1 \u{b7} DELL P2419H");
        assert_eq!(
            rows[1].detail,
            "DELL P2419H \u{b7} 1920 \u{d7} 1080 \u{b7} Primary"
        );
        assert_eq!(rows[3].detail, "1080 \u{d7} 1920", "no name");
        assert_eq!(
            rows[4].detail,
            "Parsec Virtual Display \u{b7} 1920 \u{d7} 1080"
        );
        let choices: Vec<Option<usize>> = rows.iter().map(|r| r.choice).collect();
        assert_eq!(choices, [None, Some(0), Some(1), Some(2), Some(3)]);
        assert!(rows.iter().all(|r| r.usable));
        let chosen = |rows: &[DisplayRow]| -> Vec<bool> { rows.iter().map(|r| r.chosen).collect() };
        assert_eq!(chosen(&rows), [true, false, false, false, false], "primary");
        // `monitor = 3` is the fourth display.
        let virtual_display = display_rows(&displays, Some(3));
        assert_eq!(chosen(&virtual_display), [false, false, false, false, true]);
        assert_eq!(virtual_display.len(), 5, "no extra row");
    }

    #[test]
    fn a_saved_display_that_is_not_connected_says_so() {
        let displays = lab_displays();
        let rows = display_rows(&displays, Some(5));
        assert_eq!(rows.len(), 6);
        let missing = rows.last().expect("a row");
        assert_eq!(missing.label, "Display 6 (not connected)");
        assert_eq!(missing.detail, "Using the primary display");
        assert!(missing.chosen && !missing.usable);
        assert_eq!(missing.choice, Some(5));
        assert!(
            rows[..5].iter().all(|r| !r.chosen && r.usable),
            "the others are choices"
        );
        // No displays known (not yet listed): only the primary and the saved one.
        let none = display_rows(&[], Some(0));
        assert_eq!(none.len(), 2);
        assert_eq!(none[0].detail, "");
        assert_eq!(none[1].label, "Display 1 (not connected)");
        // A primary without a name says only its number.
        let unnamed = vec![Display {
            name: None,
            width: 2560,
            height: 1440,
            primary: true,
        }];
        assert_eq!(display_rows(&unnamed, None)[0].detail, "Now Display 1");
    }

    #[test]
    fn widgets_with_their_own_display_are_counted_and_moved() {
        assert_eq!(own_displays(&Config::default()), 0);
        let config = Config::parse(
            "[general]\nmonitor = 3\n[widgets.relative]\nmonitor = 3\n[widgets.wind]\nenabled = false\nmonitor = 1\n",
        )
        .expect("parses");
        assert_eq!(own_displays(&config), 2, "also a widget that is off");
        assert_eq!(own_displays_note(0), None);
        assert_eq!(
            own_displays_note(1).as_deref(),
            Some("1 widget has its own display. Choosing a display moves it too.")
        );
        assert_eq!(
            own_displays_note(2).as_deref(),
            Some("2 widgets have their own display. Choosing a display moves them too.")
        );
        // The same choice writes only while widgets have their own.
        assert!(!display_changes(Some(3), Some(3), 0));
        assert!(display_changes(Some(3), Some(3), 2));
        assert!(!display_changes(None, None, 0));
        assert!(display_changes(None, Some(3), 0));
        assert!(display_changes(Some(0), None, 0));
        assert_eq!(display_number(0), 1);
    }

    #[test]
    fn the_header_says_what_the_overlay_does() {
        assert_eq!(Overlay::NotRunning.status(), "Overlay not running");
        let running = |hidden, moving| Overlay::Running { hidden, moving };
        assert_eq!(running(false, false).status(), "Overlay running");
        assert_eq!(running(true, false).status(), "Widgets hidden");
        assert!(running(false, true).status().starts_with("Moving"));
        assert!(running(true, true).is_running());
        assert!(!Overlay::Starting.is_running());
    }
}
