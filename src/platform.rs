use crate::model::Hotkeys;
use std::{ptr, sync::mpsc, thread, time::Duration};
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::{SystemInformation::GetLocalTime, Time::SystemTimeToFileTime},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn preferred_language() -> crate::i18n::Language {
    if std::env::args_os().any(|argument| argument == "--demo") {
        return crate::i18n::Language::English;
    }
    let portable = std::env::args_os().any(|argument| argument == "--portable");
    crate::config::path(portable)
        .ok()
        .and_then(|path| crate::config::load(&path).ok())
        .map(|settings| settings.language)
        .unwrap_or_default()
}

pub fn message(text: &str) {
    let language = preferred_language();
    let localized = if let Some(option) = text
        .strip_prefix("Unknown option: ")
        .and_then(|text| text.split_once("\n\n").map(|(option, _)| option))
    {
        language
            .text("Unknown option: {option}\n\nUse --help to see available options.")
            .replace("{option}", option)
    } else {
        language.text(text).into()
    };
    // SAFETY: Strings remain alive for the duration of the modal call.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(&localized).as_ptr(),
            wide("Multi-Monitor Brightness").as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Show,
    TogglePopup(Anchor),
    Settings,
    Schedule,
    CheckUpdates,
    Quit,
}

pub const PREFERENCES_TITLE: &str = "Multi-Monitor Brightness — Preferences";
#[cfg(feature = "tray-smoke-test")]
pub const POPUP_TITLE: &str = "Multi-Monitor Brightness — Brightness";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Anchor {
    pub fn has_area(self) -> bool {
        self.left < self.right && self.top < self.bottom
    }
}

impl From<tray_icon::Rect> for Anchor {
    fn from(rect: tray_icon::Rect) -> Self {
        Self {
            left: rect.position.x as i32,
            top: rect.position.y as i32,
            right: (rect.position.x + rect.size.width as f64) as i32,
            bottom: (rect.position.y + rect.size.height as f64) as i32,
        }
    }
}

pub fn cursor_in(anchor: Anchor) -> bool {
    let mut point = windows_sys::Win32::Foundation::POINT::default();
    unsafe {
        GetCursorPos(&mut point) != 0
            && point.x >= anchor.left
            && point.x <= anchor.right
            && point.y >= anchor.top
            && point.y <= anchor.bottom
    }
}

struct MonitorArea {
    work: [i32; 4],
    scale: f32,
}

fn monitor_area(anchor: Option<Anchor>) -> MonitorArea {
    use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*, UI::HiDpi::*};
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point);
    }
    if let Some(a) = anchor {
        point = POINT {
            x: a.left.midpoint(a.right),
            y: a.top.midpoint(a.bottom),
        };
    }
    let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut dpi_x = 96;
    let mut dpi_y = 96;
    // SAFETY: Windows supplies the monitor; the output structs have the documented layout.
    let available = unsafe {
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        GetMonitorInfoW(monitor, &mut info) != 0
    };
    let work = if available {
        [
            info.rcWork.left,
            info.rcWork.top,
            info.rcWork.right,
            info.rcWork.bottom,
        ]
    } else {
        [
            0,
            0,
            unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(320),
            unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(240),
        ]
    };
    MonitorArea {
        work,
        scale: dpi_x.max(96) as f32 / 96.0,
    }
}

fn fit_size(
    work: [i32; 4],
    desired: egui::Vec2,
    pixels_per_point: f32,
    reserved: [f32; 2],
) -> egui::Vec2 {
    let available = egui::vec2(
        ((work[2] - work[0]) as f32 / pixels_per_point - reserved[0]).max(1.0),
        ((work[3] - work[1]) as f32 / pixels_per_point - reserved[1]).max(1.0),
    );
    desired.min(available).floor()
}

/// Leave room for the native title bar and taskbar, including on a 200% 1080p display.
pub fn preferences_size(zoom: f32) -> egui::Vec2 {
    let primary = monitor_area(Some(Anchor {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    }));
    fit_size(
        primary.work,
        egui::vec2(620.0, 780.0),
        primary.scale * zoom,
        [32.0, 64.0],
    )
}

pub fn preferences_geometry(
    anchor: Option<Anchor>,
    ctx: &egui::Context,
    saved: Option<crate::model::PreferencesPlacement>,
) -> (egui::Pos2, egui::Vec2) {
    let area = monitor_area(
        saved
            .map(|placement| position_anchor(placement.position))
            .or(anchor),
    );
    let scale = area.scale * ctx.zoom_factor();
    let chrome = ctx.input(|input| {
        input
            .viewport()
            .outer_rect
            .zip(input.viewport().inner_rect)
            .map(|(outer, inner)| (outer.size() - inner.size()).max(egui::Vec2::ZERO))
            .unwrap_or(egui::vec2(16.0, 40.0))
    });
    let desired = saved.map_or_else(
        || ctx.viewport_rect().size(),
        |placement| egui::vec2(placement.size[0] as f32, placement.size[1] as f32),
    );
    let size = fit_size(
        area.work,
        desired.max(egui::vec2(500.0, 360.0)),
        scale,
        [chrome.x + 16.0 / scale, chrome.y + 16.0 / scale],
    );
    let anchor = anchor.unwrap_or(Anchor {
        left: area.work[2] - 30,
        top: area.work[3] + 8,
        right: area.work[2] - 8,
        bottom: area.work[3] + 30,
    });
    let width = ((size.x + chrome.x) * scale).round() as i32;
    let height = ((size.y + chrome.y) * scale).round() as i32;
    let (x, y) = if let Some(placement) = saved {
        clamp_origin(area.work, placement.position, width, height)
    } else {
        place_popup(area.work, anchor, width, height)
    };
    let current_scale = ctx.pixels_per_point();
    (
        egui::pos2(x as f32 / current_scale, y as f32 / current_scale),
        size,
    )
}

#[cfg(feature = "tray-smoke-test")]
pub fn preferences_near_tray(anchor: Anchor, position: [i32; 2], size: [u32; 2]) -> bool {
    let area = monitor_area(Some(anchor));
    let expected = place_popup(area.work, anchor, size[0] as i32, size[1] as i32);
    (position[0] - expected.0).abs() <= 2 && (position[1] - expected.1).abs() <= 2
}

pub fn popup_geometry(
    anchor: Option<Anchor>,
    desired: egui::Vec2,
    ctx: &egui::Context,
    saved: Option<[i32; 2]>,
) -> (egui::Pos2, egui::Vec2) {
    let area = monitor_area(saved.map(position_anchor).or(anchor));
    let target_scale = area.scale * ctx.zoom_factor();
    let size = fit_size(
        area.work,
        desired,
        target_scale,
        [16.0 / target_scale, 16.0 / target_scale],
    );
    let anchor = anchor.unwrap_or(Anchor {
        left: area.work[2] - 30,
        top: area.work[3] + 8,
        right: area.work[2] - 8,
        bottom: area.work[3] + 30,
    });
    let width = (size.x * target_scale).round() as i32;
    let height = (size.y * target_scale).round() as i32;
    let (x, y) = if let Some(position) = saved {
        clamp_origin(area.work, position, width, height)
    } else {
        place_popup(area.work, anchor, width, height)
    };
    // Commands are expressed in the calling viewport's points, including egui zoom.
    let current_scale = ctx.pixels_per_point();
    (
        egui::pos2(x as f32 / current_scale, y as f32 / current_scale),
        size,
    )
}

fn position_anchor([x, y]: [i32; 2]) -> Anchor {
    Anchor {
        left: x,
        right: x,
        top: y,
        bottom: y,
    }
}

pub fn window_can_be_remembered(position: [i32; 2], outer_width: u32) -> bool {
    let [x, y] = position;
    let [left, top, right, bottom] = monitor_area(Some(position_anchor(position))).work;
    let window_right = x.saturating_add_unsigned(outer_width);
    y >= top - 16 && y <= bottom - 28 && window_right.min(right).saturating_sub(x.max(left)) >= 64
}

fn clamp_origin(work: [i32; 4], [x, y]: [i32; 2], width: i32, height: i32) -> (i32, i32) {
    (
        x.clamp(work[0] + 8, (work[2] - width - 8).max(work[0] + 8)),
        y.clamp(work[1] + 8, (work[3] - height - 8).max(work[1] + 8)),
    )
}

fn place_popup(work: [i32; 4], anchor: Anchor, width: i32, height: i32) -> (i32, i32) {
    let x = ((anchor.left + anchor.right - width) / 2)
        .clamp(work[0] + 8, (work[2] - width - 8).max(work[0] + 8));
    let above = anchor.top - height - 8;
    let y = if above >= work[1] + 8 {
        above
    } else {
        anchor.bottom + 8
    };
    (
        x,
        y.clamp(work[1] + 8, (work[3] - height - 8).max(work[1] + 8)),
    )
}

#[cfg(feature = "tray-smoke-test")]
pub fn popup_window_state() -> (bool, bool) {
    unsafe extern "system" fn find(
        window: windows_sys::Win32::Foundation::HWND,
        data: isize,
    ) -> i32 {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(window, &mut pid);
        }
        if pid != std::process::id() {
            return 1;
        }
        let mut text = [0u16; 256];
        let n = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
        if String::from_utf16_lossy(&text[..n.max(0) as usize]) == POPUP_TITLE {
            unsafe {
                *(data as *mut (bool, bool)) =
                    (IsWindowVisible(window) != 0, IsIconic(window) != 0);
            }
        }
        1
    }
    let mut state = (false, false);
    unsafe {
        EnumWindows(Some(find), &mut state as *mut _ as isize);
    }
    state
}

pub enum HotkeyEvent {
    Action(Action),
    Registered(Result<(), String>),
}
enum HotkeyCommand {
    Configure(Hotkeys),
    Shutdown,
}

pub struct HotkeyService {
    commands: mpsc::Sender<HotkeyCommand>,
    pub events: mpsc::Receiver<HotkeyEvent>,
}

impl HotkeyService {
    pub fn new(ctx: egui::Context) -> Result<Self, String> {
        let (commands, receiver) = mpsc::channel();
        let (sender, events) = mpsc::channel();
        thread::Builder::new()
            .name("global-hotkeys".into())
            .spawn(move || {
                let emit = |event| {
                    let _ = sender.send(event);
                    ctx.request_repaint();
                };
                loop {
                    match receiver.recv_timeout(Duration::from_millis(30)) {
                        Ok(HotkeyCommand::Configure(hotkeys)) => {
                            unregister();
                            emit(HotkeyEvent::Registered(register(&hotkeys)));
                        }
                        Ok(HotkeyCommand::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    let mut msg = MSG::default();
                    // SAFETY: Only this thread registers these thread-scoped hotkeys and drains its queue.
                    while unsafe {
                        PeekMessageW(&mut msg, ptr::null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE)
                    } != 0
                    {
                        let action = match msg.wParam {
                            1 => Action::Up,
                            2 => Action::Down,
                            3 => Action::Show,
                            _ => continue,
                        };
                        emit(HotkeyEvent::Action(action));
                    }
                }
                unregister();
            })
            .map_err(|e| format!("Could not start shortcuts: {e}"))?;
        Ok(Self { commands, events })
    }

    pub fn configure(&self, hotkeys: &Hotkeys) {
        let _ = self
            .commands
            .send(HotkeyCommand::Configure(hotkeys.clone()));
    }
}

impl Drop for HotkeyService {
    fn drop(&mut self) {
        let _ = self.commands.send(HotkeyCommand::Shutdown);
    }
}

fn unregister() {
    for id in 1..=3 {
        unsafe {
            UnregisterHotKey(ptr::null_mut(), id);
        }
    }
}

fn register(hotkeys: &Hotkeys) -> Result<(), String> {
    hotkeys.validate()?;
    if !hotkeys.enabled {
        return Ok(());
    }
    for (index, key) in [&hotkeys.up, &hotkeys.down, &hotkeys.show]
        .iter()
        .enumerate()
    {
        let modifiers = if key.ctrl { MOD_CONTROL } else { 0 }
            | if key.alt { MOD_ALT } else { 0 }
            | if key.shift { MOD_SHIFT } else { 0 }
            | MOD_NOREPEAT;
        // SAFETY: Thread-scoped registration; the message queue is drained by this same thread.
        if unsafe {
            RegisterHotKey(
                ptr::null_mut(),
                index as i32 + 1,
                modifiers,
                key.virtual_key().unwrap(),
            )
        } == 0
        {
            let error = std::io::Error::last_os_error();
            unregister(); // Avoid leaving only some of the configured keys registered.
            return Err(format!(
                "Could not register {} ({error}). Choose another shortcut and apply again.",
                key.label()
            ));
        }
    }
    Ok(())
}

pub fn local_clock() -> (i64, u16) {
    let mut time = SYSTEMTIME::default();
    let mut file = FILETIME::default();
    // Treat the local wall-clock date as UTC only to obtain a consecutive calendar-day key.
    // SAFETY: Both output structs are valid and have the exact Windows ABI layout.
    unsafe {
        GetLocalTime(&mut time);
        SystemTimeToFileTime(&time, &mut file);
    }
    let ticks = (file.dwHighDateTime as u64) << 32 | file.dwLowDateTime as u64;
    (
        (ticks / 864_000_000_000) as i64,
        time.wHour * 60 + time.wMinute,
    )
}

pub struct Tray {
    _icon: tray_icon::TrayIcon,
    menu_items: [tray_icon::menu::MenuItem; 7],
    pub events: mpsc::Receiver<Action>,
    #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
    menu_handler: std::sync::Arc<dyn Fn(tray_icon::menu::MenuEvent) + Send + Sync>,
    #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
    menu_ids: [tray_icon::menu::MenuId; 7],
    #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
    click_handler: std::sync::Arc<dyn Fn(tray_icon::TrayIconEvent) + Send + Sync>,
}

impl Tray {
    pub fn new(ctx: egui::Context, language: crate::i18n::Language) -> Result<Self, String> {
        use tray_icon::{
            Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
            menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
        };
        let show = MenuItem::new(language.text("Brightness"), true, None);
        let settings = MenuItem::new(language.text("Settings"), true, None);
        let schedule = MenuItem::new(language.text("Schedule"), true, None);
        let updates = MenuItem::new(language.text("Check for updates"), true, None);
        let up = MenuItem::new(language.text("Brightness +"), true, None);
        let down = MenuItem::new(language.text("Brightness -"), true, None);
        let quit = MenuItem::new(language.text("Quit Multi-Monitor Brightness"), true, None);
        let menu = Menu::with_items(&[
            &show,
            &settings,
            &schedule,
            &updates,
            &PredefinedMenuItem::separator(),
            &up,
            &down,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(|e| e.to_string())?;
        let ids = [
            show.id().clone(),
            settings.id().clone(),
            schedule.id().clone(),
            updates.id().clone(),
            up.id().clone(),
            down.id().clone(),
            quit.id().clone(),
        ];
        #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
        let menu_ids = ids.clone();
        let (sender, events) = mpsc::channel();
        let menu_sender = sender.clone();
        let menu_ctx = ctx.clone();
        let menu_handler: std::sync::Arc<dyn Fn(MenuEvent) + Send + Sync> =
            std::sync::Arc::new(move |event: MenuEvent| {
                let action = if event.id == ids[0] {
                    Action::Show
                } else if event.id == ids[1] {
                    Action::Settings
                } else if event.id == ids[2] {
                    Action::Schedule
                } else if event.id == ids[3] {
                    Action::CheckUpdates
                } else if event.id == ids[4] {
                    Action::Up
                } else if event.id == ids[5] {
                    Action::Down
                } else if event.id == ids[6] {
                    Action::Quit
                } else {
                    return;
                };
                let _ = menu_sender.send(action);
                menu_ctx.request_repaint();
            });
        let handler = menu_handler.clone();
        MenuEvent::set_event_handler(Some(move |event| handler(event)));
        let click_handler: std::sync::Arc<dyn Fn(TrayIconEvent) + Send + Sync> =
            std::sync::Arc::new(move |event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    rect,
                    ..
                } = event
                {
                    let _ = sender.send(Action::TogglePopup(rect.into()));
                    ctx.request_repaint();
                }
            });
        let handler = click_handler.clone();
        TrayIconEvent::set_event_handler(Some(move |event| handler(event)));
        // Avoid shrinking the executable's padded artwork into the notification area.
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64) as u32;
        let icon =
            Icon::from_rgba(crate::icon::tray_rgba(size), size, size).map_err(|e| e.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Multi-Monitor Brightness")
            .with_icon(icon)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            _icon: tray,
            menu_items: [show, settings, schedule, updates, up, down, quit],
            events,
            #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
            menu_handler,
            #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
            menu_ids,
            #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
            click_handler,
        })
    }

    pub fn set_language(&self, language: crate::i18n::Language) {
        for (item, key) in self.menu_items.iter().zip([
            "Brightness",
            "Settings",
            "Schedule",
            "Check for updates",
            "Brightness +",
            "Brightness -",
            "Quit Multi-Monitor Brightness",
        ]) {
            item.set_text(language.text(key));
        }
    }

    pub fn anchor(&self) -> Option<Anchor> {
        self._icon
            .rect()
            .map(Anchor::from)
            .filter(|anchor| anchor.has_area())
    }

    #[cfg(feature = "tray-smoke-test")]
    pub fn dispatch_click_for_test(&self) {
        let rect = self._icon.rect().expect("tray icon rectangle");
        self.dispatch_click_at_for_test(rect);
    }

    #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
    pub fn dispatch_click_at_for_test(&self, rect: tray_icon::Rect) {
        (self.click_handler)(tray_icon::TrayIconEvent::Click {
            id: self._icon.id().clone(),
            position: rect.position,
            rect,
            button: tray_icon::MouseButton::Left,
            button_state: tray_icon::MouseButtonState::Up,
        });
    }

    /// Exercise the exact installed menu callback and IDs in a live-window regression test.
    #[cfg(feature = "ui-capture")]
    pub fn dispatch_recording_click(&self) {
        let rect = self._icon.rect();
        if rect.is_none() {
            eprintln!(
                "Windows did not report tray icon geometry; using the popup fallback anchor."
            );
        }
        self.dispatch_click_at_for_test(rect.unwrap_or_default());
    }

    #[cfg(any(feature = "tray-smoke-test", feature = "ui-capture"))]
    pub fn dispatch_menu_for_test(&self, action: Action) {
        let index = match action {
            Action::Show => 0,
            Action::Settings => 1,
            Action::Schedule => 2,
            Action::CheckUpdates => 3,
            Action::Up => 4,
            Action::Down => 5,
            Action::Quit => 6,
            Action::TogglePopup(_) => 0,
        };
        (self.menu_handler)(tray_icon::menu::MenuEvent {
            id: self.menu_ids[index].clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_coordinates_clamp_after_monitor_removal_and_preserve_negative_origins() {
        let left_monitor = [-1920, -180, 0, 900];
        assert_eq!(
            clamp_origin(left_monitor, [-1500, 120], 620, 480),
            (-1500, 120)
        );
        let remaining_monitor = [0, 46, 1920, 1040];
        assert_eq!(
            clamp_origin(remaining_monitor, [-1500, -120], 620, 480),
            (8, 54)
        );
        assert_eq!(
            clamp_origin(remaining_monitor, [i32::MAX, i32::MAX], 620, 480),
            (1292, 552)
        );
    }

    #[test]
    fn preferences_fit_beside_the_right_hand_tray_at_each_scale() {
        for work in [[0, 0, 1920, 1040], [-2560, -300, 0, 1100]] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let chrome = egui::vec2(16.0, 40.0);
                let size = fit_size(
                    work,
                    egui::vec2(620.0, 780.0),
                    scale,
                    [chrome.x + 16.0 / scale, chrome.y + 16.0 / scale],
                );
                let outer = ((size + chrome) * scale).round();
                let anchor = Anchor {
                    left: work[2] - 40,
                    top: work[3],
                    right: work[2] - 16,
                    bottom: work[3] + 24,
                };
                let (x, y) = place_popup(work, anchor, outer.x as i32, outer.y as i32);
                assert!(x >= work[0] + 8 && y >= work[1] + 8);
                assert_eq!(x + outer.x as i32, work[2] - 8);
                assert!(y + outer.y as i32 <= work[3] - 8);
            }
        }
    }

    #[test]
    fn high_dpi_windows_fit_the_work_area_instead_of_clipping_the_footer() {
        let work = [0, 0, 1920, 1040];
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let preferences = fit_size(work, egui::vec2(620.0, 780.0), scale, [32.0, 64.0]);
            assert!((preferences.y + 64.0) * scale <= 1040.0);
            assert!((preferences.x + 32.0) * scale <= 1920.0);
            let popup = fit_size(
                work,
                egui::vec2(360.0, 640.0),
                scale,
                [16.0 / scale, 16.0 / scale],
            );
            let anchor = Anchor {
                left: 1850,
                top: 1040,
                right: 1875,
                bottom: 1065,
            };
            let width = (popup.x * scale).round() as i32;
            let height = (popup.y * scale).round() as i32;
            let (x, y) = place_popup(work, anchor, width, height);
            assert!(x >= 8 && y >= 8);
            assert!(x + width <= 1912 && y + height <= 1032);
        }
    }

    #[test]
    fn popup_stays_in_work_area_for_each_taskbar_edge_and_negative_monitors() {
        for work in [[0, 0, 1920, 1040], [-2560, -300, 0, 1100]] {
            for (left, top) in [
                (work[0], work[1]),
                (work[2] - 25, work[1]),
                (work[0], work[3]),
                (work[2] - 25, work[3]),
            ] {
                // Sizes include a 150% DPI popup.
                for (width, height) in [(360, 412), (540, 618)] {
                    let (x, y) = place_popup(
                        work,
                        Anchor {
                            left,
                            top,
                            right: left + 25,
                            bottom: top + 25,
                        },
                        width,
                        height,
                    );
                    assert!(x >= work[0] + 8 && x + width <= work[2] - 8);
                    assert!(y >= work[1] + 8 && y + height <= work[3] - 8);
                    if top == work[1] {
                        assert!(y > top);
                    } else {
                        assert!(y + height < top);
                    }
                }
            }
        }
    }
}
