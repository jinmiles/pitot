//! What the window shows and what clicks do: the overlay's switches, the display the widgets show on, the
//! background opacity and text size sliders, one switch per widget, updates, and Quit. Drawn with the component
//! library's controls in the window's look ([`style`]): a header, then a card per section.

use futures::channel::mpsc::UnboundedSender;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, WindowControlArea, div, prelude::*, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::radio::Radio;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::slider::{Slider, SliderEvent, SliderState};
use gpui_component::switch::Switch;
use gpui_component::{Disableable as _, Sizable as _, h_flex, v_flex};
use pitot_overlay::config;
use pitot_overlay::platform::{self, ControlEvent, ControlLink, OverlayCommand};
use velopack::UpdateInfo;

use crate::model::{self, Overlay, Update};
use crate::style;
use crate::updates::{self, Event, Updater};

/// A setting of the Appearance section, each with its own slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    /// `[general] background_opacity`.
    Opacity,
    /// `[general] text_size`.
    TextSize,
}

impl Setting {
    const ALL: [Self; 2] = [Self::Opacity, Self::TextSize];

    fn range(self) -> model::Range {
        match self {
            Self::Opacity => model::OPACITY,
            Self::TextSize => model::TEXT_SIZE,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Opacity => "Background opacity",
            Self::TextSize => "Text size",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            Self::Opacity => "Widget backgrounds only; text and graphs stay as they are",
            Self::TextSize => "Widgets keep their size, so larger text fits fewer rows",
        }
    }

    fn in_config(self, config: &config::Config) -> u8 {
        match self {
            Self::Opacity => config.general.background_opacity,
            Self::TextSize => config.general.text_size,
        }
    }

    /// Shows `value` on the widgets without saving it.
    fn preview(self, value: u8) -> OverlayCommand {
        match self {
            Self::Opacity => OverlayCommand::BackgroundPreview(value),
            Self::TextSize => OverlayCommand::TextSizePreview(value),
        }
    }

    /// Tells the overlay what the file holds.
    fn saved(self, value: u8) -> OverlayCommand {
        match self {
            Self::Opacity => OverlayCommand::BackgroundSaved(value),
            Self::TextSize => OverlayCommand::TextSizeSaved(value),
        }
    }

    /// Writes `value` into the file at `path`, in place.
    fn save(self, path: &std::path::Path, value: u8) -> Result<(), config::ConfigError> {
        match self {
            Self::Opacity => config::save_background_opacity(path, value),
            Self::TextSize => config::save_text_size(path, value),
        }
    }
}

/// A percent slider: the library's state, its value as shown, and whether it is being moved (the file still holds
/// the value from before).
struct PercentSlider {
    state: Entity<SliderState>,
    value: u8,
    adjusting: bool,
}

/// The window's part in updates: the installation, if it runs from one, and where update threads send news.
pub struct Updates {
    pub updater: Option<Updater>,
    pub events: UnboundedSender<Event>,
}

pub struct Panel {
    overlay: Overlay,
    /// Per widget of [`model::widgets`], whether it is enabled in `config.toml`.
    enabled: Vec<bool>,
    /// The connected displays in Pitot's order, as of the last look: when the window opened or was activated, or
    /// the file changed.
    displays: Vec<model::Display>,
    /// `[general] monitor`.
    monitor: Option<usize>,
    /// How many widgets have a `monitor` of their own.
    own_displays: usize,
    /// The sliders of [`Setting::ALL`], in its order.
    sliders: [PercentSlider; 2],
    /// `[general] check_updates`.
    check_updates: bool,
    update: Update,
    /// What the update button installs, once downloaded.
    pending: Option<Box<UpdateInfo>>,
    updates: Updates,
    /// The version shown in the header.
    version: SharedString,
    /// The last problem, such as a configuration file that does not parse.
    note: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

impl Panel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, updates: Updates) -> Self {
        let mut subscriptions = vec![cx.observe_window_activation(window, |panel, window, cx| {
            let active = window.is_window_active();
            // The widgets are always on top; the window goes above them while it is used.
            ControlLink::keep_above_widgets(active);
            if active {
                // The file may have been edited elsewhere while the window was in the background.
                panel.load_config();
                panel.show_file_values(window, cx);
            } else {
                // A slider let go of in another window saves what it shows.
                for setting in Setting::ALL {
                    panel.finish(setting, window, cx);
                }
            }
            cx.notify();
        })];
        let overlay = if platform::send_to_overlay(OverlayCommand::Hello) {
            // Settles when the answer arrives.
            Overlay::Running {
                hidden: false,
                moving: false,
            }
        } else {
            Overlay::NotRunning
        };
        let defaults = config::Config::default();
        let sliders = Setting::ALL.map(|setting| {
            let range = setting.range();
            let value = setting.in_config(&defaults);
            let state = cx.new(|_| {
                SliderState::new()
                    .min(f32::from(range.min))
                    .max(f32::from(range.max))
                    .step(f32::from(range.step))
                    .default_value(f32::from(value))
            });
            PercentSlider {
                state,
                value,
                adjusting: false,
            }
        });
        for setting in Setting::ALL {
            let state = sliders[setting as usize].state.clone();
            // A drag or a key previews on the widgets; letting go (or each key step) saves.
            subscriptions.push(cx.subscribe_in(
                &state,
                window,
                move |panel, _, event: &SliderEvent, window, cx| match event {
                    SliderEvent::Change(value) => {
                        panel.preview(setting, percent(value.start()), cx)
                    }
                    SliderEvent::Release(value) => {
                        panel.preview(setting, percent(value.start()), cx);
                        panel.finish(setting, window, cx);
                    }
                },
            ));
        }
        let installed = updates.updater.as_ref().map(Updater::version);
        let mut panel = Self {
            overlay,
            enabled: model::enabled(&defaults),
            displays: Vec::new(),
            monitor: defaults.general.monitor,
            own_displays: 0,
            sliders,
            check_updates: defaults.general.check_updates,
            update: if updates.updater.is_some() {
                Update::Off
            } else {
                Update::NotInstalled
            },
            pending: None,
            updates,
            version: model::version_text(installed.as_deref()).into(),
            note: None,
            _subscriptions: subscriptions,
        };
        panel.load_config();
        panel.show_file_values(window, cx);
        // Once per opening of the window.
        panel.follow_check_setting();
        panel
    }

    /// Whether an update is being installed: the window stays open until the installer takes over.
    pub fn installing(&self) -> bool {
        self.update.installing()
    }

    /// Reads `config.toml`, and lists the displays again, which may have changed too. A slider being moved keeps
    /// its own value until it is saved.
    fn load_config(&mut self) {
        self.displays = platform::displays()
            .into_iter()
            .map(|monitor| model::Display {
                name: monitor.name,
                width: monitor.rect.width,
                height: monitor.rect.height,
                primary: monitor.primary,
            })
            .collect();
        let Some(path) = config::config_file() else {
            self.note = Some("No APPDATA folder: the configuration cannot be found.".into());
            return;
        };
        match config::load_or_create(&path) {
            Ok(config) => {
                self.enabled = model::enabled(&config);
                self.monitor = config.general.monitor;
                self.own_displays = model::own_displays(&config);
                self.check_updates = config.general.check_updates;
                for setting in Setting::ALL {
                    let slider = &mut self.sliders[setting as usize];
                    if !slider.adjusting {
                        slider.value = setting.in_config(&config);
                    }
                }
                self.note = None;
            }
            Err(e) => self.note = Some(e.to_string().into()),
        }
    }

    /// Puts the values read from the file on the sliders that are not being moved.
    fn show_file_values(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for slider in &self.sliders {
            if slider.adjusting {
                continue;
            }
            let value = f32::from(slider.value);
            slider.state.update(cx, |state, cx| {
                if state.value().start() != value {
                    state.set_value(value, window, cx);
                }
            });
        }
    }

    /// Takes news from the overlay. Returns `true` when the window should close.
    pub fn on_event(
        &mut self,
        event: ControlEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match event {
            ControlEvent::State { hidden, moving } => {
                self.overlay = Overlay::Running { hidden, moving };
            }
            ControlEvent::ConfigChanged => {
                self.load_config();
                self.show_file_values(window, cx);
                self.follow_check_setting();
            }
            // The overlay quits for the update; the window closes once the installer waits for it.
            ControlEvent::Close if self.installing() => self.overlay = Overlay::NotRunning,
            ControlEvent::Close => return true,
            ControlEvent::Activate => {}
        }
        cx.notify();
        false
    }

    /// Takes news from an update thread. Returns `true` when the window should close.
    pub fn on_update(&mut self, event: Event, cx: &mut Context<Self>) -> bool {
        match event {
            Event::State(state) => {
                // A check that went on after checks were turned off shows nothing; an install always shows.
                let installs = state.installing() || state == Update::InstallFailed;
                if !self.check_updates && !installs {
                    return false;
                }
                self.update = state;
            }
            Event::Ready(update) => {
                if !self.check_updates {
                    return false;
                }
                self.update = Update::Ready {
                    version: update.TargetFullRelease.Version.clone(),
                };
                self.pending = Some(update);
            }
            Event::Quit => return true,
        }
        cx.notify();
        false
    }

    /// Starts a check when `[general] check_updates` is on and none runs, and shows that checks are off when it is
    /// off. With checks off, nothing is sent over the network.
    fn follow_check_setting(&mut self) {
        let Some(updater) = self.updates.updater.clone() else {
            return;
        };
        if !self.check_updates {
            if !self.update.installing() {
                self.update = Update::Off;
                self.pending = None;
            }
            return;
        }
        if !self.update.may_check() {
            return;
        }
        self.update = Update::Checking;
        let events = self.updates.events.clone();
        updates::check_and_download(updater, move |event| {
            let _ = events.unbounded_send(event);
        });
    }

    fn set_check_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        let saved = config::config_file()
            .ok_or_else(|| "No APPDATA folder: the configuration cannot be found.".to_owned())
            .and_then(|path| config::save_check_updates(&path, on).map_err(|e| e.to_string()));
        match saved {
            Ok(()) => self.load_config(),
            Err(e) => self.note = Some(e.into()),
        }
        self.follow_check_setting();
        cx.notify();
    }

    /// The update button: quits the overlay, installs the downloaded update, and starts Pitot again on it.
    fn install_update(&mut self, cx: &mut Context<Self>) {
        let (Some(updater), Some(update)) = (self.updates.updater.clone(), self.pending.take())
        else {
            return;
        };
        self.update = Update::Closing {
            version: update.TargetFullRelease.Version.clone(),
        };
        let events = self.updates.events.clone();
        updates::install(updater, update, move |event| {
            let _ = events.unbounded_send(event);
        });
        cx.notify();
    }

    /// Sends `command`; an overlay that does not answer is not running any more.
    fn send(&mut self, command: OverlayCommand) {
        if !platform::send_to_overlay(command) {
            self.overlay = Overlay::NotRunning;
        }
    }

    fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if let Overlay::Running { hidden, .. } = &mut self.overlay {
            // Shown at once; the overlay's answer settles it.
            *hidden = !shown;
        }
        self.send(OverlayCommand::SetHidden(!shown));
        cx.notify();
    }

    fn set_moving(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Overlay::Running { moving, hidden } = &mut self.overlay {
            *moving = on;
            // Moving shows the widgets.
            *hidden &= !on;
        }
        self.send(OverlayCommand::SetMoving(on));
        cx.notify();
    }

    fn start_overlay(&mut self, cx: &mut Context<Self>) {
        match platform::start_overlay() {
            Ok(()) => self.overlay = Overlay::Starting,
            Err(e) => self.note = Some(format!("Cannot start the overlay: {e}").into()),
        }
        cx.notify();
    }

    fn set_widget(&mut self, name: &'static str, on: bool, cx: &mut Context<Self>) {
        let saved = config::config_file()
            .ok_or_else(|| "No APPDATA folder: the configuration cannot be found.".to_owned())
            .and_then(|path| config::save_enabled(&path, name, on).map_err(|e| e.to_string()));
        match saved {
            // The overlay sees the file change and reloads it.
            Ok(()) => self.load_config(),
            Err(e) => self.note = Some(e.into()),
        }
        cx.notify();
    }

    /// Puts every widget on display `choice` (`None`: the primary display): writes `[general] monitor` and removes
    /// the widgets' own in place. The overlay sees the file change, reloads it, and moves the widgets.
    fn set_display(&mut self, choice: Option<usize>, cx: &mut Context<Self>) {
        if !model::display_changes(choice, self.monitor, self.own_displays) {
            return;
        }
        let saved = config::config_file()
            .ok_or_else(|| "No APPDATA folder: the configuration cannot be found.".to_owned())
            .and_then(|path| config::save_display(&path, choice).map_err(|e| e.to_string()));
        match saved {
            Ok(()) => self.load_config(),
            Err(e) => self.note = Some(e.into()),
        }
        cx.notify();
    }

    /// Shows `value` on the slider's label and on the widgets, without saving it.
    fn preview(&mut self, setting: Setting, value: u8, cx: &mut Context<Self>) {
        let slider = &mut self.sliders[setting as usize];
        slider.adjusting = true;
        if value == slider.value {
            return;
        }
        slider.value = value;
        // Without an overlay there is nothing to show it on; the value is saved when the slider is let go.
        let _ = platform::send_to_overlay(setting.preview(value));
        cx.notify();
    }

    /// Ends a move of a slider: saves its value into `config.toml` and tells the overlay what the file now holds.
    fn finish(&mut self, setting: Setting, window: &mut Window, cx: &mut Context<Self>) {
        let slider = &mut self.sliders[setting as usize];
        if !std::mem::take(&mut slider.adjusting) {
            return;
        }
        let value = slider.value;
        let saved = config::config_file()
            .ok_or_else(|| "No APPDATA folder: the configuration cannot be found.".to_owned())
            .and_then(|path| setting.save(&path, value).map_err(|e| e.to_string()));
        // The file's value, which is the old one if the save failed.
        self.load_config();
        self.show_file_values(window, cx);
        if let Err(e) = saved {
            self.note = Some(e.into());
        }
        // Also without a saved value, so the overlay goes back to what the file holds.
        let _ = platform::send_to_overlay(setting.saved(self.sliders[setting as usize].value));
        cx.notify();
    }

    /// The window's title bar, drawn by the window itself in place of Windows' own: the title and the version, with
    /// the minimize and close buttons in the corner, then the overlay's state, with *Quit Pitot* on the right. It
    /// stays in view while the sections below it scroll.
    ///
    /// The window is dragged by the title and the state line. Windows learns which part is which from GPUI's hit
    /// test (`window_control_area`), so the buttons are kept beside the dragging areas, not inside them: a press on
    /// a dragging area starts Windows' move before the press reaches an element on it.
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let dot = if self.overlay.is_running() {
            style::running()
        } else {
            style::stopped()
        };
        let title = h_flex()
            .flex_1()
            .h_full()
            .pl(style::gutter())
            .window_control_area(WindowControlArea::Drag)
            .child(
                h_flex()
                    .items_baseline()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(style::title_size())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Pitot"),
                    )
                    .child(dim_text(self.version.clone())),
            );
        let state = h_flex()
            .flex_1()
            .h_full()
            .gap(px(8.0))
            .pl(style::gutter())
            .window_control_area(WindowControlArea::Drag)
            .text_size(style::small_size())
            .text_color(style::text_dim())
            .child(div().size(px(8.0)).rounded_full().bg(dot))
            .child(self.overlay.status());
        let quit = Button::new("quit")
            .label("Quit Pitot")
            .outline()
            .small()
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| {
                crate::app::save_placement(window);
                platform::send_to_overlay(OverlayCommand::Quit);
                cx.quit();
            }));
        v_flex()
            .child(
                h_flex()
                    .h(style::title_bar_height())
                    .child(title)
                    .child(caption_button(Caption::Minimize))
                    .child(caption_button(Caption::Close)),
            )
            .child(
                h_flex()
                    .h(px(40.0))
                    .pb(px(4.0))
                    .child(state)
                    .child(div().px(style::gutter()).child(quit)),
            )
    }

    fn overlay_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match self.overlay {
            Overlay::Running { hidden, moving } => vec![
                setting_row(
                    "Show widgets",
                    Some("Off hides every widget until you turn it on again".into()),
                    Switch::new("show").checked(!hidden).on_click(cx.listener(
                        |panel, on: &bool, _, cx| panel.set_shown(*on, cx),
                    )),
                ),
                setting_row(
                    "Move widgets",
                    Some("Drag widgets with the mouse; they snap to the screen's edges and to each other, and their places are saved".into()),
                    Switch::new("move").checked(moving).on_click(cx.listener(
                        |panel, on: &bool, _, cx| panel.set_moving(*on, cx),
                    )),
                ),
            ],
            Overlay::NotRunning | Overlay::Starting => vec![
                setting_row(
                    "The overlay is not running",
                    Some("Starts it with the widgets of config.toml".into()),
                    Button::new("start")
                        .label("Start")
                        .primary()
                        .small()
                        .disabled(self.overlay != Overlay::NotRunning || self.installing())
                        .on_click(cx.listener(|panel, _: &ClickEvent, _, cx| {
                            panel.start_overlay(cx)
                        })),
                ),
            ],
        }
    }

    /// The Display section: a note while widgets have a display of their own, then a row per choice. A click
    /// anywhere on a row chooses it.
    fn display_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let note = model::own_displays_note(self.own_displays).map(|note| {
            div()
                .px(style::row_padding())
                .py(px(10.0))
                .text_size(style::small_size())
                .text_color(style::text_dim())
                .child(note)
                .into_any_element()
        });
        let rows = model::display_rows(&self.displays, self.monitor)
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let choice = row.choice;
                let usable = row.usable;
                let radio = Radio::new(("display-radio", index))
                    .checked(row.chosen)
                    .disabled(!usable)
                    .tab_stop(false)
                    .on_click(
                        cx.listener(move |panel, _: &bool, _, cx| panel.set_display(choice, cx)),
                    );
                let detail = (!row.detail.is_empty()).then(|| row.detail.into());
                let text = text_block(row.label.into(), detail);
                let line = h_flex()
                    .id(("display", index))
                    .gap(px(12.0))
                    .px(style::row_padding())
                    .py(px(10.0))
                    .child(radio)
                    .child(text)
                    .when(row.chosen, |line| line.bg(style::chosen()));
                if usable {
                    line.cursor_pointer()
                        .hover(|s| s.bg(style::hover()))
                        .active(|s| s.bg(style::pressed()))
                        .on_click(cx.listener(move |panel, _: &ClickEvent, _, cx| {
                            panel.set_display(choice, cx)
                        }))
                        .into_any_element()
                } else {
                    line.opacity(0.4).into_any_element()
                }
            });
        note.into_iter().chain(rows).collect()
    }

    /// A setting's row: its label and percent, a line of detail, and a slider that previews on the widgets while it
    /// moves and saves when it is let go. With the focus, the arrow keys step it.
    fn slider_row(&self, setting: Setting) -> AnyElement {
        let slider = &self.sliders[setting as usize];
        v_flex()
            .gap(px(2.0))
            .px(style::row_padding())
            .py(px(10.0))
            .child(
                h_flex().justify_between().child(setting.label()).child(
                    div()
                        .text_color(style::text_dim())
                        .child(format!("{}%", slider.value)),
                ),
            )
            .child(small_dim(setting.detail()))
            .child(
                div().pt(px(8.0)).child(
                    Slider::new(&slider.state)
                        .horizontal()
                        .accessibility_label(setting.label()),
                ),
            )
            .into_any_element()
    }

    /// The update checks' switch, which always says what a check sends and where, and what the last check found.
    fn update_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let switch = setting_row(
            "Check for updates",
            Some(model::UPDATE_DISCLOSURE.into()),
            Switch::new("check-updates")
                .checked(self.check_updates)
                .disabled(self.installing())
                .on_click(cx.listener(|panel, on: &bool, _, cx| panel.set_check_updates(*on, cx))),
        );
        let status = self.update.line().map(|line| {
            div()
                .px(style::row_padding())
                .py(px(10.0))
                .text_size(style::small_size())
                .text_color(style::text_dim())
                .child(line)
                .into_any_element()
        });
        std::iter::once(switch).chain(status).collect()
    }

    /// The install button, while a downloaded update waits: above the sections, in the accent.
    fn update_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let label = self.update.button()?;
        Some(
            v_flex()
                .gap(px(4.0))
                .px(style::gutter())
                .pb(px(12.0))
                .child(
                    Button::new("update")
                        .label(label)
                        .primary()
                        .w_full()
                        .on_click(
                            cx.listener(|panel, _: &ClickEvent, _, cx| panel.install_update(cx)),
                        ),
                )
                .child(small_dim("Restarts the overlay and this window")),
        )
    }

    fn widget_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        model::widgets()
            .iter()
            .zip(self.enabled.iter().copied())
            .enumerate()
            .map(|(index, (widget, on))| {
                let name = widget.name;
                setting_row(
                    widget.label,
                    None,
                    Switch::new(("widget", index))
                        .checked(on)
                        .accessibility_label(widget.label)
                        .on_click(cx.listener(move |panel, on: &bool, _, cx| {
                            panel.set_widget(name, *on, cx)
                        })),
                )
            })
            .collect()
    }
}

impl Render for Panel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.header(cx);
        let update_banner = self.update_banner(cx);
        let overlay = card(self.overlay_rows(cx));
        let display = card(self.display_rows(cx));
        let appearance = card(Setting::ALL.map(|setting| self.slider_row(setting)).into());
        let widgets = card(self.widget_rows(cx));
        let updates = card(self.update_rows(cx));
        // The sections scroll when they do not fit; the header, the update button, and a problem stay above them.
        let sections = v_flex()
            .id("sections")
            .flex_1()
            .min_h(px(0.0))
            .pb(style::gutter())
            .child(section("Overlay"))
            .child(overlay)
            .child(section("Display"))
            .child(display)
            .child(section("Appearance"))
            .child(appearance)
            .child(section("Widgets"))
            .child(widgets)
            .child(section("Updates"))
            .child(updates)
            .overflow_y_scrollbar();
        let top = v_flex()
            .border_b_1()
            .border_color(style::line())
            .child(header)
            .children(update_banner)
            .when_some(self.note.clone(), |top, note| {
                // A parse error of the file points at its column with a line of carets, which only lines up in a
                // monospace font.
                let multiline = note.contains('\n');
                top.child(
                    div()
                        .px(style::gutter())
                        .pb(px(12.0))
                        .text_size(style::small_size())
                        .text_color(style::stopped())
                        .when(multiline, |note| note.font_family(style::MONO_FONT))
                        .child(note),
                )
            });
        v_flex()
            .size_full()
            .bg(style::background())
            .text_color(style::text())
            .font_family(style::FONT)
            .text_size(style::text_size())
            .child(top)
            .child(sections)
    }
}

/// A button of the title bar's corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caption {
    Minimize,
    Close,
}

/// A title bar button as Windows 11 draws its own: 46 px wide, the full height of the bar, a 10 px glyph of Windows'
/// icon font, a lighter background under the pointer, and red under it for close. It has no click handler: GPUI
/// tells Windows that the area is the minimize or close button, and Windows acts on the click, as for its own
/// title bar (close sends `WM_CLOSE`, which the window handles as before).
fn caption_button(caption: Caption) -> impl IntoElement {
    let (id, glyph, area) = match caption {
        Caption::Minimize => ("minimize", style::GLYPH_MINIMIZE, WindowControlArea::Min),
        Caption::Close => ("close", style::GLYPH_CLOSE, WindowControlArea::Close),
    };
    let close = caption == Caption::Close;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(46.0))
        .h_full()
        .font_family(style::ICON_FONT)
        .text_size(px(10.0))
        .text_color(style::text())
        .window_control_area(area)
        .hover(move |s| {
            if close {
                s.bg(style::close_hover()).text_color(gpui::white())
            } else {
                s.bg(style::hover())
            }
        })
        .active(move |s| {
            if close {
                s.bg(style::close_pressed()).text_color(gpui::white())
            } else {
                s.bg(style::pressed())
            }
        })
        .child(glyph)
}

/// A slider's value as a whole percent.
fn percent(value: f32) -> u8 {
    value.round().clamp(0.0, f32::from(u8::MAX)) as u8
}

/// A section's title above its card: small and grey, in sentence case.
fn section(title: &'static str) -> Div {
    div()
        .px(style::gutter())
        .pt(px(20.0))
        .pb(px(8.0))
        .text_size(style::small_size())
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(style::text_dim())
        .child(title)
}

/// A section's rows on a card, a divider between each two.
fn card(rows: Vec<AnyElement>) -> Div {
    let mut card = v_flex()
        .mx(style::gutter())
        .rounded(style::radius())
        .bg(style::card())
        .overflow_hidden();
    for (n, row) in rows.into_iter().enumerate() {
        if n > 0 {
            card = card.child(div().mx(style::row_padding()).h(px(1.0)).bg(style::line()));
        }
        card = card.child(row);
    }
    card
}

/// A row of a card: a label with an optional line of detail on the left, and its control on the right.
fn setting_row(
    label: &'static str,
    detail: Option<SharedString>,
    control: impl IntoElement,
) -> AnyElement {
    h_flex()
        .justify_between()
        .gap(px(16.0))
        .px(style::row_padding())
        .py(px(10.0))
        .child(text_block(label.into(), detail))
        .child(div().flex_none().child(control))
        .into_any_element()
}

/// A label and, below it, an optional line of detail.
fn text_block(label: SharedString, detail: Option<SharedString>) -> Div {
    v_flex()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(2.0))
        .child(label)
        .when_some(detail, |text, detail| text.child(small_dim(detail)))
}

fn small_dim(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(style::small_size())
        .text_color(style::text_dim())
        .child(text.into())
}

fn dim_text(text: SharedString) -> Div {
    div()
        .text_size(style::small_size())
        .text_color(style::text_dim())
        .child(text)
}
