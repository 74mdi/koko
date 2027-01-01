use crate::anim::Tween;
use crate::appearance::{self, hex, parse_hex, r_lg, r_md, r_row, r_sm, Appearance, Shape, PRESETS};
use crate::design::{self, Palette, Theme as DTheme, *};
use crate::icons::*;
use crate::identity::{mix, slot, user_color, GLYPHS};
use crate::tokens::{layout_for, Layout};
use koko_client_core::{Attachment, Core, CoreError, Event, Message, Role, ServerIcon, ServerInfo, State, ICON_FONTS};
use koko_client_core::update;
use iced::font::Weight;
use iced::widget::{button, column, container, mouse_area, row, scrollable, Row, space, stack, text, text_input, tooltip, Column};
use iced::{Background, Border, Color, Element, Fill, Font, Length, Point, Size, Subscription, Task, Theme};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const FONT_REGULAR: &[u8] = include_bytes!("../assets/PaperMono-Regular.subset.ttf");
const FONT_MEDIUM: &[u8] = include_bytes!("../assets/PaperMono-Medium.subset.ttf");
const FAMILY: Font = Font::with_name("Paper Mono");
const MEDIUM: Font = Font { weight: Weight::Medium, ..Font::with_name("Paper Mono") };
/// Rows rendered at once. Scrolling to the top grows the window and pages older history in.
const WINDOW_STEP: usize = 60;
/// Most messages held for one open channel. A bound, not a budget: past this, older history is a search or a jump
/// away rather than a scroll away, and the memory one channel can take is decided here rather than by how far someone
/// scrolled.
const MAX_WINDOW: usize = 300;
/// Error toasts close themselves after this long.
const NOTICE_TTL: Duration = Duration::from_secs(8);
const TYPING_TTL: Duration = Duration::from_secs(5);

/// A yes/no setting kept as a one-character file in the config dir.
fn flag(dir: &std::path::Path, name: &str, default: bool) -> bool {
    std::fs::read_to_string(dir.join(name)).map(|t| t.trim() == "1").unwrap_or(default)
}

fn save_flag(name: &str, on: bool) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(name), if on { "1" } else { "0" });
}

fn data_dir() -> PathBuf {
    if let Ok(d) = koko_core::env_var("KOKO_DATA_DIR") {
        return PathBuf::from(d);
    }
    let base = koko_platform::paths::config_dir();
    let dir = base.join("koko");
    // Rename migration: the old config dir (login, drafts, cache) moves over once.
    match koko_core::migrate_legacy_path(&base.join("cord"), &dir) {
        Ok(true) => eprintln!("koko: moved {}/cord to {}", base.display(), dir.display()),
        Ok(false) => {}
        Err(e) => eprintln!("koko: could not move the old cord config dir: {e}"),
    }
    dir
}

/// What the tray asks for. Windows, macOS and Linux (through StatusNotifierItem) send these.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(any(windows, target_os = "macos", target_os = "linux")), allow(dead_code))]
pub(crate) enum Action {
    Open,
    Quit,
    /// Linux only: the tray host accepted the icon, so closing the window may hide it.
    #[cfg(target_os = "linux")]
    Ready,
}

#[cfg(any(windows, target_os = "macos"))]
fn tray_create() -> bool {
    crate::tray::create()
}

/// Linux starts its tray from a subscription (the D-Bus side is async) and reports back with Action::Ready.
#[cfg(not(any(windows, target_os = "macos")))]
fn tray_create() -> bool {
    false
}

/// Whether the desktop client has a display to open a window on, as a plain function of the two variables, so the
/// decision can be tested without touching the environment.
#[cfg(target_os = "linux")]
fn missing_display(display: Option<&std::ffi::OsStr>, wayland: Option<&std::ffi::OsStr>) -> bool {
    display.is_none() && wayland.is_none()
}

/// On Linux, no display means no window: say so and stop, rather than letting iced_winit panic out of `run`.
#[cfg(target_os = "linux")]
fn no_display() -> bool {
    missing_display(
        std::env::var_os("DISPLAY").as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").as_deref(),
    )
}

/// macOS and Windows always have a display in the sense this asks about; there is nothing to check.
#[cfg(not(target_os = "linux"))]
fn no_display() -> bool {
    false
}

pub fn run() -> iced::Result {
    // A window needs a display. Without one, iced_winit panicked out of `Create event loop` with a raw
    // `Os(OsError { ... })` and SIGABRT - which is what someone running the client from a systemd unit or over SSH saw.
    // This is a sentence and a non-zero exit, not a headless mode: the client draws, and there is nowhere to draw.
    if no_display() {
        eprintln!(
            "koko: no display - this client opens a window, and neither DISPLAY nor WAYLAND_DISPLAY is set.\n\
             Run it from a desktop session, or give it a display server (for example Xvfb) to draw on."
        );
        std::process::exit(1);
    }
    // A download staged by the updater is installed before anything opens.
    if koko_client_core::update::apply_pending(&data_dir()) {
        return Ok(());
    }
    iced::application(App::boot, App::update, App::view)
        .title("Koko")
        .subscription(App::subscription)
        .theme(App::theme)
        .font(FONT_REGULAR)
        .font(FONT_MEDIUM)
        .default_font(FAMILY)
        .window(iced::window::Settings {
            icon: iced::window::icon::from_rgba(include_bytes!("../assets/tray-64.rgba").to_vec(), 64, 64).ok(),
            ..Default::default()
        })
        .window_size(Size::new(1100.0, 720.0))
        .exit_on_close_request(false)
        .run()
}

/// Where the update check stands, shown in settings.
#[derive(Debug, Clone, PartialEq)]
enum Upd {
    Idle,
    Checking,
    Current,
    Available(update::Found),
    Downloading,
    Staged(String),
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Pane {
    Channels,
    Messages,
    Members,
}

#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    NewServer,
    JoinServer,
    NewChannel(i64),
    NewDm,
    Invite(String),
    Search,
    Appearance,
    ServerSettings(i64),
    RenameChannel(i64),
    DeleteChannel(i64),
    LeaveServer(i64),
    DeleteServer(i64),
    NewCategory(i64),
    RenameCategory(i64),
}

/// Lets iced restart the event subscription only when the core instance changes (never).
#[derive(Clone)]
struct CoreKey(Core);

impl Hash for CoreKey {
    fn hash<H: Hasher>(&self, h: &mut H) {
        0u8.hash(h);
    }
}

/// Row height in the small popup menus.
const CMENU_ROW: f32 = 28.0;

const MSG_LIST: &str = "msgs";

fn msg_id(id: i64) -> iced::widget::Id {
    iced::widget::Id::from(format!("m{id}"))
}

/// Finds where a message sits in the message list and returns the list offset (distance from the bottom) that puts it near the top.
struct Locate {
    target: iced::widget::Id,
    list: iced::widget::Id,
    rel: Option<f32>,
    view: Option<(f32, f32)>,
}

impl iced::advanced::widget::Operation<Option<f32>> for Locate {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation<Option<f32>>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&iced::widget::Id>, bounds: iced::Rectangle) {
        if id == Some(&self.target) {
            self.rel = Some(bounds.y);
        }
    }

    fn scrollable(&mut self, id: Option<&iced::widget::Id>, bounds: iced::Rectangle, content: iced::Rectangle, _: iced::Vector, _: &mut dyn iced::advanced::widget::operation::Scrollable) {
        if id == Some(&self.list) {
            self.view = Some((content.y, content.height - bounds.height));
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Option<f32>> {
        let to = self.rel.zip(self.view).map(|(y, (top, room))| (room - (y - top - SPACE_2)).clamp(0.0, room.max(0.0)));
        iced::advanced::widget::operation::Outcome::Some(to)
    }
}

struct App {
    core: Core,
    tray_on: bool,
    signed_in: bool,
    // sign-in form
    server_in: String,
    user_in: String,
    pass_in: String,
    registering: bool,
    busy: bool,
    // view of the core
    state: Option<State>,
    online: bool,
    sel_server: Option<i64>,
    current: Option<i64>,
    msgs: Vec<Message>,
    window: usize,
    loading_older: bool,
    /// A real scroll has happened in this channel, so an offset of 0 means the top rather than not laid out yet.
    scrolled_once: bool,
    /// Follow the newest messages by pinning the view to the bottom. Turned off as soon as the person scrolls away
    /// from the bottom, because an anchored list re-pins itself on every content change - which is how a message
    /// arriving pulled a reader out of history.
    anchor: bool,
    typing: Vec<(i64, String, Instant)>,
    selected_msg: Option<i64>,
    // composer
    input: String,
    /// The words of the last message queued for each channel, so a refusal can give them back instead of
    /// dropping a paragraph someone wrote. Android has done this since 4.3.19 and iOS since 4.3.22; the desktop
    /// only said "Message not sent" and let the text go.
    last_sent: std::collections::HashMap<i64, String>,
    /// What was typed in each channel and not sent yet. One composer for the whole window meant a paragraph written
    /// in one room stayed in the box after switching to another, and the next Enter sent it to the wrong place -
    /// seen on v4.3.25: a line written for #general landed in #random. Android has kept a draft per channel all along.
    drafts: std::collections::HashMap<i64, String>,
    /// The first message that was unread when this channel was opened. Opening marks the channel read, so the
    /// position has to be taken at that moment; without it the list drops the person at the bottom with no way to
    /// see where they had got to. Android has drawn this line since 4.3.4 (`Divider("unread", ...)`).
    /// Messages that arrived while the person was reading history. The list deliberately does not yank the view for
    /// them, so it has to offer a way back: without this, "stop following the newest message" meant "never see it
    /// again unless you scroll", which is the half of the rule that made the follow feel broken.
    new_while_away: usize,
    /// The newest message id this client had while it was following. What "new" is measured against.
    newest_seen: Option<i64>,
    unread_from: Option<i64>,
    /// How many messages were unread when the channel was opened. The list is empty at that moment - the page
    /// arrives a beat later - so the position is worked out once the messages are there.
    unread_count: usize,
    /// Set when the last write of the appearance to the account failed. The settings panel promises the account
    /// holds these values, so a refusal has to be visible rather than swallowed.
    ap_sync_failed: bool,
    reply: Option<i64>,
    editing: Option<i64>,
    // chrome
    pane: Pane,
    members_open: bool,
    chan_open: bool,
    chan_w: f32,
    mem_w: f32,
    drag: Option<Grip>,
    member_info: Option<Result<koko_client_core::MemberInfo, String>>,
    width: f32,
    height: f32,
    /// Where the context menu opens: the pointer position when the message was right-clicked.
    menu_at: Point,
    /// Server whose settings a sub-dialog (rename, delete, new category) was opened from; closing it returns there.
    back_to: Option<i64>,
    /// Channel whose category picker is open in server settings.
    cat_menu: Option<i64>,
    ap: Appearance,
    pal: &'static Palette,
    pal_cache: Vec<(Appearance, &'static Palette)>,
    accent_in: String,
    reduce_motion: bool,
    notify: bool,
    hide_text: bool,
    autostart: bool,
    updates: bool,
    upd: Upd,
    member_menu: Option<String>,
    msg_menu: Option<i64>,
    hl: Tween,
    /// Smooth scroll to a quoted message: eased distance from the bottom, and the last offset the list reported.
    jump: Tween,
    jumping: bool,
    scroll_off: f32,
    /// The height of the list's viewport, learned from the scrollable's own bounds. The list draws only the rows
    /// near it, so it has to know how much of the content is on screen; a guess would put the band in the wrong
    /// place on a short window.
    viewport_h: std::cell::Cell<f32>,
    dialog: Option<Dialog>,
    dialog_text: String,
    dm_hits: Vec<String>,
    set_name: String,
    set_letter: String,
    set_font: &'static str,
    set_fg: String,
    set_bg: String,
    results: Vec<Message>,
    /// Decoded image handles, with the bytes each one costs and when it was last drawn. A handle built inside the
    /// draw call is a new one every frame (and iced's rasteriser then draws an image whose load has not landed, which
    /// panics), so one per message; and the set is capped in bytes, because decoded pixels are about twice the file
    /// and a channel someone scrolled through once would otherwise stay resident for the life of the window.
    image_handles: std::cell::RefCell<std::collections::HashMap<i64, (iced::widget::image::Handle, usize, u64, f32, Option<iced::Rectangle<u32>>)>>,
    /// Bumped for every image drawn, so the least recently drawn handle is the one that goes first.
    image_tick: std::cell::Cell<u64>,
    frame_log_at: std::cell::Cell<Option<Instant>>,
    notice: Option<String>,
    /// A file the person asked to open whose bytes were not here yet. The press fetches it; when it lands this opens
    /// it, so one press opens a file instead of one press and a notice telling them to try again.
    pending_open: Option<i64>,
    notice_since: Option<Instant>,
}

/// The picture rule all four clients share: fill the column width, cap the height, crop at the centre. These are the
/// desktop's numbers; iOS caps at 240 points and the web at 260 pixels, and each client uses its own units.
const COLUMN_W: f32 = 360.0;
/// The shared picture cap. 240 on every client - iOS in points, Android in dp, web and desktop in pixels - so there
/// is one number to check rather than one per surface. Do not re-derive it from a neighbouring rule.
const PICTURE_CAP: f32 = 240.0;


#[derive(Debug, Clone)]
enum Msg {
    TrayInit,
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Tray(Action),
    CloseRequested(iced::window::Id),
    ServerIn(String),
    UserIn(String),
    PassIn(String),
    ToggleRegister,
    Submit,
    Authed(Result<(), CoreError>),
    SignOut,
    SelServer(Option<i64>),
    Open(i64),
    CycleChannel(i32),
    Opened(Result<Vec<Message>, CoreError>),
    Older(Result<Vec<Message>, CoreError>),
    Pane(Pane),
    ToggleMembers,
    SetTheme(DTheme),
    SetShape(Shape),
    SetReduceMotion(bool),
    SetNotify(bool),
    SetHideText(bool),
    SetAutostart(bool),
    SetUpdates(bool),
    UpdateCheck,
    UpdateFound(Result<Option<update::Found>, String>),
    UpdateGet,
    UpdateStaged(Result<String, String>),
    SetAccent(Option<[u8; 3]>),
    AccentIn(String),
    Synced(Option<(String, String, String)>),
    /// Whether the last write of the appearance to the account succeeded. The panel says these values are saved on
    /// the account so other devices follow, and the write's result used to be dropped into a tick, so a refusal left
    /// that sentence standing with nothing saved.
    AppearancePushed(bool),
    Resized(Size),
    /// A click that lands on a dialog's own card; it must not reach the scrim behind it.
    Keep,
    Core(Event),
    Input(String),
    Send,
    Select(i64),
    JumpTo(i64),
    /// Follow the conversation again: back to the newest message, and count nothing as unseen.
    JumpNewest,
    /// The page around a jumped-to message has loaded (0 when it failed).
    JumpLoaded(i64),
    /// The rebuilt list has had a frame to lay out; scroll to the target now.
    JumpNow(i64),
    /// An upload finished (or did not). The row appears from the ack, so this only carries the refusal.
    FileSent(Result<String, CoreError>),
    FileSynced,
    OpenFile(i64),
    JumpAt(Option<f32>),
    Reply(i64),
    Edit(i64),
    Delete(i64),
    CancelCompose,
    /// Scroll offset, and whether the view is at the bottom (which re-engages following new messages).
    Scrolled(f32, bool),
    /// Put the view back where the person was after older history arrived above it.
    RestoreScroll(Option<f32>),
    /// Test-only: scroll the message list to an absolute offset.
    DebugScroll(f32),
    OpenDialog(Dialog),
    DialogIn(String),
    DialogOk,
    DialogCancel,
    NewInvite(i64),
    Done(Result<(), CoreError>),
    Dm(Result<i64, CoreError>),
    Invite(Result<String, CoreError>),
    Admin(i64, String, bool),
    Kick(i64, String),
    DeleteCategory(i64),
    Cmd(Result<String, String>),
    JoinCode(String),
    /// Opens or closes the category picker for one channel in server settings.
    CategoryMenu(Option<i64>),
    SetCategory(i64, Option<i64>),
    Tick,
    MemberMenu(Option<String>),
    /// A clicked link in a message: an http(s) address opens in the browser, anything else is a member name.
    Link(String),
    ToggleChannels,
    GripDown(Grip),
    GripMove(iced::Point),
    GripUp,
    GripCollapse(Grip),
    Info(Result<koko_client_core::MemberInfo, CoreError>),
    CopyName(String),
    MessageUser(String),
    DismissNotice,
    ClearSelect,
    DmHits(String, Vec<String>),
    OpenSettings(i64),
    PickMention(String),
    OpenDialogPrefill(Dialog, String),
    SetName(String),
    SetLetter(String),
    SetFont(&'static str),
    SetFg(String),
    SetBg(String),
    SaveSettings(i64),
    ClearIcon(i64),
    PickDm(String),
    MsgMenu(Option<i64>),
    CopyText(String),
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Grip {
    Channels,
    Members,
}

const PANEL_MIN: f32 = 140.0;
const PANEL_MAX: f32 = 360.0;
const MSG_MIN: f32 = 320.0;
const GRIP_W: f32 = 6.0;
const TIME_W: f32 = 38.0;
/// The advance of the app's own default font at `TEXT_BASE`, measured from a frame rather than guessed: a
/// 23-character line of message text is 175 pixels wide. This is the only constant in the cut - the width it is
/// divided into comes from the panel actually being drawn, so a dragged panel cuts where it really ends.
const GLYPH_W: f32 = 7.6;

/// Panel sizes and open state, kept in the data dir: `channels_w members_w channels_open members_open`.
fn load_panels(dir: &std::path::Path) -> (f32, f32, bool, bool) {
    let t = std::fs::read_to_string(dir.join("panels")).unwrap_or_default();
    let v: Vec<&str> = t.split_whitespace().collect();
    let f = |i: usize, d: f32| v.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(d).clamp(PANEL_MIN, PANEL_MAX);
    let b = |i: usize| v.get(i).map(|x| *x != "0").unwrap_or(true);
    (f(0, SIZE_LIST), f(1, SIZE_MEMBERS), b(2), b(3))
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// A UTC instant moved onto the reader's own clock. Display only: nothing stored or sent changes.
fn local(ms: i64) -> i64 {
    ms + koko_platform::time::local_offset_seconds(ms) * 1000
}

fn ymd(ms: i64) -> String {
    let (y, m, d) = civil(local(ms).div_euclid(86_400_000));
    format!("{y}-{m:02}-{d:02}")
}

/// What to call a day: today and yesterday by name, anything else by its date. `day` and `today` are day numbers in
/// the reader's own zone (see `local`), so a message sent at 23:30 UTC that is already tomorrow locally is filed
/// under tomorrow and says "today".
fn day_label(day: i64, today: i64) -> String {
    if day == today {
        "today".to_string()
    } else if day == today - 1 {
        "yesterday".to_string()
    } else {
        let (y, m, d) = civil(day);
        format!("{y}-{m:02}-{d:02}")
    }
}

fn hhmm(ms: i64) -> String {
    // The chat used to print UTC: a person in Casablanca read every message an hour off, and the member dates were
    // a day out for anything near midnight. The offset is asked for at each message's own instant, so a zone that
    // changes offset mid-year gets each message right instead of applying today's offset to all of them.
    let s = local(ms).div_euclid(1000);
    format!("{:02}:{:02}", (s / 3600).rem_euclid(24), (s / 60).rem_euclid(60))
}

/// The 12-hex code from a "... with invite code <code>" message.
fn invite_code(content: &str) -> Option<String> {
    let rest = content.split(" with invite code ").nth(1)?;
    let code: String = rest.chars().take(12).collect();
    (code.len() == 12 && code.chars().all(|c| c.is_ascii_hexdigit())).then_some(code)
}

/// Bytes as a person reads them. A file size is not a number anyone wants in bytes.
fn human_bytes(n: i64) -> String {
    let n = n.max(0) as f64;
    if n < 1024.0 {
        format!("{n:.0} B")
    } else if n < 1024.0 * 1024.0 {
        format!("{:.0} KB", n / 1024.0)
    } else if n < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", n / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", n / (1024.0 * 1024.0 * 1024.0))
    }
}

/// Test-only scroll driver: middle of the list, then the top, once the window has had time to lay out.
fn scroll_test_events() -> impl iced::futures::Stream<Item = f32> {
    iced::stream::channel(4, |mut out: iced::futures::channel::mpsc::Sender<f32>| async move {
        use iced::futures::SinkExt;
        tokio::time::sleep(Duration::from_secs(12)).await;
        // One cycle is scroll away and back to the top, which loads one more page of older history. Four of them take
        // a sixty-row window to the 300-row cap, which is the case the memory numbers are about.
        for _ in 0..4 {
            let _ = out.send(400.0).await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            let _ = out.send(0.0).await;
            tokio::time::sleep(Duration::from_secs(4)).await;
        }
        std::future::pending::<()>().await;
    })
}

/// Test-only: fires once, after the list has laid out, to ask for a jump.
fn jump_test_events() -> impl iced::futures::Stream<Item = i64> {
    iced::stream::channel(1, |mut out: iced::futures::channel::mpsc::Sender<i64>| async move {
        use iced::futures::SinkExt;
        let id = std::env::var("KOKO_JUMP_TEST").ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        tokio::time::sleep(Duration::from_secs(14)).await;
        let _ = out.send(id).await;
        std::future::pending::<()>().await;
    })
}

fn err(e: CoreError) -> String {
    e.to_string()
}

impl App {
    fn boot() -> (App, Task<Msg>) {
        let dir = data_dir();
        let core = match Core::open(dir.to_str(), true) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("cannot open cache in {}: {e}", dir.display());
                std::process::exit(1);
            }
        };
        let panels = load_panels(&dir);
        let ap = std::fs::read_to_string(dir.join("appearance"))
            .map(|t| Appearance::parse(&t))
            .or_else(|_| std::fs::read_to_string(dir.join("theme")).map(|t| Appearance { theme: DTheme::from_name(t.trim()), ..Appearance::default() }))
            .unwrap_or_default();
        appearance::set_shape(ap.shape);
        let reduce_motion = std::fs::read_to_string(dir.join("reduce_motion")).map(|t| t.trim() == "1").unwrap_or(false);
        crate::anim::set_reduced(reduce_motion);
        let pal: &'static Palette = Box::leak(Box::new(ap.palette()));
        let info = core.session_info();
        let app = App {
            tray_on: false,
            signed_in: info.is_some(),
            server_in: info.map(|i| i.server).unwrap_or_else(|| "http://127.0.0.1:8080".into()),
            state: core.state(),
            online: false,
            core,
            user_in: String::new(),
            pass_in: String::new(),
            registering: false,
            busy: false,
            sel_server: None,
            current: None,
            msgs: vec![],
            window: WINDOW_STEP,
            scrolled_once: false,
            anchor: true,
            loading_older: false,
            typing: vec![],
            selected_msg: None,
            input: String::new(),
            last_sent: std::collections::HashMap::new(),
            drafts: std::collections::HashMap::new(),
            new_while_away: 0,
            newest_seen: None,
            unread_from: None,
            ap_sync_failed: false,
            unread_count: 0,
            reply: None,
            editing: None,
            pane: Pane::Channels,
            members_open: panels.3,
            chan_open: panels.2,
            chan_w: panels.0,
            mem_w: panels.1,
            drag: None,
            member_info: None,
            width: 1100.0,
            height: 720.0,
            menu_at: Point::ORIGIN,
            back_to: None,
            cat_menu: None,
            accent_in: ap.accent.map(hex).unwrap_or_default(),
            reduce_motion,
            notify: flag(&dir, "notify", true),
            hide_text: flag(&dir, "hide_text", false),
            autostart: koko_platform::autostart::is_enabled(),
            updates: flag(&dir, "updates", true),
            upd: Upd::Idle,
            ap,
            pal,
            pal_cache: vec![(ap, pal)],
            member_menu: None,
            msg_menu: None,
            jump: Tween::new(0.0, MS_UI, EASE_OUT),
            jumping: false,
            scroll_off: 0.0,
            viewport_h: std::cell::Cell::new(0.0),
            hl: Tween::new(0.0, if koko_core::env_var_os("KOKO_REDUCED_MOTION").is_some() { 0 } else { MS_UI }, EASE_IN_OUT),
            dialog: None,
            dialog_text: String::new(),
            dm_hits: Vec::new(),
            set_name: String::new(),
            set_letter: String::new(),
            set_font: "sans",
            set_fg: "#ffffff".into(),
            set_bg: "#3a4a6a".into(),
            results: vec![],
            image_handles: std::cell::RefCell::new(Default::default()),
            image_tick: std::cell::Cell::new(0),
            frame_log_at: std::cell::Cell::new(None),
            notice: None,
            pending_open: None,
            notice_since: None,
        };
        let mut app = app;
        let mut t = Task::batch([app.first_channel(), app.sync_pull(), Task::done(Msg::TrayInit)]);
        if update::current().is_some() && app.updates {
            match update::staged(&dir) {
                Some(v) => app.upd = Upd::Staged(v),
                None => t = Task::batch([t, Task::done(Msg::UpdateCheck)]),
            }
        }
        (app, t)
    }

    fn pal(&self) -> &'static Palette {
        self.pal
    }

    /// Applies and saves a new appearance. Palettes are built once per distinct combination and kept for the
    /// life of the process (a few hundred bytes each), so views can hold `&'static Palette`.
    fn set_appearance_local(&mut self, ap: Appearance) {
        self.ap = ap;
        appearance::set_shape(ap.shape);
        self.pal = match self.pal_cache.iter().find(|(a, _)| *a == ap) {
            Some((_, p)) => p,
            None => {
                let p: &'static Palette = Box::leak(Box::new(ap.palette()));
                self.pal_cache.push((ap, p));
                p
            }
        };
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("appearance"), ap.serialize());
    }

    /// Applies a change made on this device and sends it to the account so other devices follow.
    fn set_appearance(&mut self, ap: Appearance) -> Task<Msg> {
        self.set_appearance_local(ap);
        self.sync_push()
    }

    fn sync_push(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        let ap = self.ap;
        let accent = ap.accent.map(hex).unwrap_or_default();
        Task::perform(async move { core.appearance_set(ap.theme.name(), ap.shape.name(), &accent).await }, |r| Msg::AppearancePushed(r.is_ok()))
    }

    /// Reads the account's appearance. Last write wins: the server's value replaces the local one.
    fn sync_pull(&self) -> Task<Msg> {
        if !self.signed_in {
            return Task::none();
        }
        let core = self.core.clone();
        Task::perform(async move { core.appearance_get().await }, Msg::Synced)
    }

    fn theme(&self) -> Theme {
        let p = self.pal();
        Theme::custom("koko", iced::theme::Palette { background: p.bg, text: p.ink, primary: p.accent, success: p.ok, warning: p.warn, danger: p.danger })
    }

    fn me(&self) -> String {
        self.core.session_info().map(|s| s.username).unwrap_or_default()
    }

    fn save_panels(&self) {
        let _ = std::fs::write(data_dir().join("panels"), format!("{} {} {} {}\n", self.chan_w, self.mem_w, u8::from(self.chan_open), u8::from(self.members_open)));
    }

    /// Effective (channels, members) widths: clamped so the message column keeps at least MSG_MIN.
    fn panel_w(&self) -> (f32, f32) {
        let desktop = self.layout() == Layout::Desktop;
        let avail = (self.width - SIZE_RAIL - MSG_MIN).max(2.0 * PANEL_MIN);
        let mut mem = if desktop && self.members_open && self.sel_server.is_some() { self.mem_w.clamp(PANEL_MIN, PANEL_MAX) } else { 0.0 };
        let mut chan = if self.chan_open { self.chan_w.clamp(PANEL_MIN, PANEL_MAX) } else { 0.0 };
        if chan + mem > avail {
            if chan > 0.0 {
                chan = (avail - mem).max(PANEL_MIN);
            }
            if chan + mem > avail {
                mem = (avail - chan).max(PANEL_MIN);
            }
        }
        (chan, mem)
    }

    /// Width of the author column: the longest author in the open channel, capped at 16 characters.
    fn who_w(&self) -> f32 {
        let n = self.msgs.iter().filter(|m| !m.deleted).map(|m| m.author.chars().count()).max().unwrap_or(4).clamp(3, 16);
        (n as f32 * 8.2 + 4.0).ceil()
    }

    fn gutter(&self) -> f32 {
        if self.touch() { 0.0 } else { TIME_W + self.who_w() + 2.0 * SPACE_2 }
    }

    fn layout(&self) -> Layout {
        layout_for(self.width)
    }

    fn server(&self) -> Option<&ServerInfo> {
        let id = self.sel_server?;
        self.state.as_ref()?.servers.iter().find(|s| s.id == id)
    }

    fn server_of_channel(&self, cid: i64) -> Option<&ServerInfo> {
        self.state.as_ref()?.servers.iter().find(|s| s.channels.iter().any(|c| c.id == cid))
    }

    /// A channel that is in no server and no direct message list no longer exists. The desktop used to keep its
    /// composer for one, offering a box that could never send; Android has dropped it since 4.3.18 and iOS since
    /// 4.3.23. One composer, one answer: if it is gone, say so and keep the refused words where they can be read.
    fn channel_exists(&self, id: i64) -> bool {
        let Some(st) = &self.state else { return false };
        st.dms.iter().any(|c| c.id == id) || st.servers.iter().any(|s| s.channels.iter().any(|c| c.id == id))
    }

    fn channel_name(&self, id: i64) -> String {
        let Some(st) = &self.state else { return String::new() };
        for s in &st.servers {
            if let Some(c) = s.channels.iter().find(|c| c.id == id) {
                return c.name.clone();
            }
        }
        st.dms.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// Scrolls to a message that is already in the list, growing the window if it sits just outside it.
    fn jump_to_loaded(&mut self, id: i64) -> Task<Msg> {
        if std::env::var_os("KOKO_FRAME_LOG").is_some() {
            eprintln!("jump: jump_to_loaded id={id} in_list={} current={:?}", self.msgs.iter().any(|m| m.id == id), self.current);
        }
        // Stop following new messages: an anchored list re-pins to the bottom on the next content change, which is
        // what made every jump land somewhere arbitrary.
        self.anchor = false;
        if let Some(i) = self.msgs.iter().position(|m| m.id == id) {
            let start = self.msgs.len().saturating_sub(self.window);
            if i < start {
                self.window = self.msgs.len() - i + 3;
            }
            return iced::advanced::widget::operate(Locate { target: msg_id(id), list: MSG_LIST.into(), rel: None, view: None }).map(Msg::JumpAt);
        }
        Task::none()
    }

    /// Picks the first channel when nothing is open yet.
    fn first_channel(&mut self) -> Task<Msg> {
        if self.current.is_some() {
            return Task::none();
        }
        if self.sel_server.is_none() {
            self.sel_server = self.state.as_ref().and_then(|s| s.servers.first()).map(|s| s.id);
        }
        let ch = self.server().and_then(|s| s.channels.first()).map(|c| c.id);
        match ch {
            Some(ch) => {
                let pane = self.pane;
                let t = self.open(ch);
                self.pane = pane;
                t
            }
            None => Task::none(),
        }
    }

    fn open(&mut self, ch: i64) -> Task<Msg> {
        // Re-opening the channel that is already open must not throw away how far back the person has read: a state
        // refresh, a read receipt or a reconnect all call `open` again, and resetting the window here pulled the list
        // back to the newest sixty messages under someone who had scrolled into history.
        let changed = self.current != Some(ch);
        if changed {
            if let Some(prev) = self.current {
                if self.input.trim().is_empty() {
                    self.drafts.remove(&prev);
                } else {
                    self.drafts.insert(prev, std::mem::take(&mut self.input));
                }
            }
            self.input = self.drafts.remove(&ch).unwrap_or_default();
        }
        self.current = Some(ch);
        if changed {
            self.window = WINDOW_STEP;
            self.scrolled_once = false;
            self.anchor = true;
            self.editing = None;
            self.reply = None;
            self.selected_msg = None;
            self.msgs = self.core.cached(ch, None, self.window);
        }
        // Where the person had got to, taken before opening marks the channel read.
        let unread = self
            .state
            .as_ref()
            .and_then(|st| st.servers.iter().flat_map(|s| s.channels.iter()).chain(st.dms.iter()).find(|c| c.id == ch).map(|c| c.unread))
            .unwrap_or(0);
        self.unread_from = None;
        self.unread_count = unread.max(0) as usize;
        self.place_unread();
        self.core.set_foreground(Some(ch));
        if self.layout() == Layout::Phone {
            self.pane = Pane::Messages;
        }
        let core = self.core.clone();
        let files = self.core.clone();
        Task::batch([
            Task::perform(async move { core.page(ch, None, WINDOW_STEP).await }, Msg::Opened),
            // Files posted before this client connected never arrive as frames, so ask for the channel's list.
            Task::perform(async move { let _ = files.sync_files(ch).await; }, |_| Msg::FileSynced),
        ])
    }

    /// Put the "new messages" line where the person had got to, once there is a list to put it in.
    fn place_unread(&mut self) {
        if self.unread_from.is_some() || self.unread_count == 0 {
            return;
        }
        if self.msgs.is_empty() {
            return;
        }
        let at = self.msgs.len().saturating_sub(self.unread_count);
        self.unread_from = self.msgs.get(at).map(|m| m.id);
    }

    fn refresh_msgs(&mut self) {
        if let Some(ch) = self.current {
            self.msgs = self.core.cached(ch, None, self.window);
            self.place_unread();
            if self.anchor {
                self.newest_seen = self.msgs.last().map(|m| m.id).or(self.newest_seen);
            }
        }
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let closes_menu = matches!(msg, Msg::Reply(_) | Msg::Edit(_) | Msg::Delete(_));
        let focus_composer = matches!(msg, Msg::Reply(_) | Msg::Edit(_));
        let t = self.update_inner(msg);
        let t = if focus_composer { Task::batch([t, iced::widget::operation::focus("composer")]) } else { t };
        if closes_menu {
            self.msg_menu = None;
        }
        match (&self.notice, self.notice_since) {
            (Some(_), None) => self.notice_since = Some(Instant::now()),
            (None, Some(_)) => self.notice_since = None,
            _ => {}
        }
        if let Some(i) = self.hl_index() {
            self.hl.go(i as f32 * self.row_h());
        }
        t
    }

    fn update_inner(&mut self, msg: Msg) -> Task<Msg> {
        // Window and tray plumbing. These return early because they produce their own tasks.
        match msg {
            Msg::TrayInit => {
                self.tray_on = tray_create();
                return Task::none();
            }
            Msg::Tray(Action::Open) => {
                return iced::window::oldest().and_then(|id| Task::batch([iced::window::set_mode(id, iced::window::Mode::Windowed), iced::window::gain_focus(id)]));
            }
            Msg::Tray(Action::Quit) => return iced::exit(),
            #[cfg(target_os = "linux")]
            Msg::Tray(Action::Ready) => {
                self.tray_on = true;
                return Task::none();
            }
            // With a tray, closing the window hides it. Without one, closing quits, as before.
            Msg::CloseRequested(id) => return if self.tray_on { iced::window::set_mode(id, iced::window::Mode::Hidden) } else { iced::window::close(id) },
            _ => {}
        }
        match msg {
            Msg::ServerIn(v) => self.server_in = v,
            Msg::UserIn(v) => self.user_in = v,
            Msg::PassIn(v) => self.pass_in = v,
            Msg::ToggleRegister => self.registering = !self.registering,
            Msg::Submit => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                self.notice = None;
                let (core, s, u, p, r) = (self.core.clone(), self.server_in.trim().to_string(), self.user_in.clone(), self.pass_in.clone(), self.registering);
                return Task::perform(async move { core.sign_in(s, u, p, r).await }, Msg::Authed);
            }
            Msg::Authed(r) => {
                self.busy = false;
                match r {
                    Ok(()) => {
                        self.signed_in = true;
                        self.pass_in.clear();
                        self.state = self.core.state();
                        return Task::batch([self.first_channel(), self.sync_pull()]);
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
            }
            Msg::SignOut => {
                let core = self.core.clone();
                return Task::perform(async move { core.sign_out().await }, Msg::Done);
            }
            Msg::SelServer(s) => {
                self.sel_server = s;
                if self.layout() == Layout::Phone {
                    self.pane = Pane::Channels;
                    return Task::none();
                }
                let first = match s {
                    Some(_) => self.server().and_then(|x| x.channels.first()).map(|c| c.id),
                    None => self.state.as_ref().and_then(|st| st.dms.first()).map(|c| c.id),
                };
                match first {
                    Some(ch) => return self.open(ch),
                    None => {
                        // Nothing to show in this list: do not keep the previous list's chat open.
                        self.current = None;
                        self.msgs.clear();
                        self.selected_msg = None;
                        self.reply = None;
                        self.editing = None;
                        self.core.set_foreground(None);
                    }
                }
            }
            Msg::Open(ch) => return self.open(ch),
            Msg::CycleChannel(step) => {
                let ids: Vec<i64> = self.server().map(|s| s.channels.iter().map(|c| c.id).collect()).unwrap_or_default();
                if !ids.is_empty() && self.dialog.is_none() {
                    let at = self.current.and_then(|c| ids.iter().position(|i| *i == c));
                    let next = match at {
                        Some(i) => (i as i32 + step).rem_euclid(ids.len() as i32) as usize,
                        None => 0,
                    };
                    return self.open(ids[next]);
                }
            }
            Msg::Opened(r) => match r {
                // Same rule: the page that lands when a channel opens must not replace a view someone has scrolled
                // back from, and a state refresh re-fires this.
                Ok(_) if self.anchor => self.refresh_msgs(),
                Ok(_) => {}
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::Older(r) => {
                self.loading_older = false;
                // The message that was at the top before the page arrived. Older content grows the list above it, so
                // without this the view stays at the same absolute offset and the person is thrown to a different
                // place - or, with anchor_bottom, straight back to the bottom.
                let keep = self.msgs.first().map(|m| m.id);
                // One page per scroll to the top. Loading older content changes the content height, and with
                // `anchor_bottom` the view can be reported back at 0 while it re-lays out - which read as another
                // scroll to the top and paged through the whole history in one gesture. The flag goes back to false
                // here, so the next page needs the person to scroll up again.
                self.scrolled_once = false;
                match r {
                    Ok(list) => {
                        self.window += list.len().max(1);
                        self.refresh_msgs();
                        if let Some(id) = keep {
                            // The list draws only the rows near the viewport, so the row that was at the top before
                            // the older page arrived is usually not in the tree at all, and `Locate` cannot find
                            // what was never built - which left the view where it was and the reader thrown. An
                            // offset from the same row heights the band uses is always available, so go there
                            // first; an exact answer from `Locate`, when the row happens to be drawn, lands after
                            // it and wins.
                            let mut t = iced::advanced::widget::operate(Locate { target: msg_id(id), list: MSG_LIST.into(), rel: None, view: None }).map(Msg::RestoreScroll);
                            if let Some(y) = self.est_offset_of(id) {
                                self.scroll_off = y;
                                t = Task::batch([iced::widget::operation::scroll_to(MSG_LIST, scrollable::AbsoluteOffset { x: None, y: Some(y) }), t]);
                            }
                            return t;
                        }
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
            }
            Msg::Pane(p) => self.pane = p,
            Msg::ToggleMembers => {
                self.members_open = !self.members_open;
                self.save_panels();
            }
            Msg::SetTheme(t) => return self.set_appearance(Appearance { theme: t, ..self.ap }),
            Msg::SetReduceMotion(on) => {
                self.reduce_motion = on;
                crate::anim::set_reduced(on);
                let dir = data_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("reduce_motion"), if on { "1" } else { "0" });
            }
            Msg::SetNotify(on) => {
                self.notify = on;
                save_flag("notify", on);
            }
            Msg::SetHideText(on) => {
                self.hide_text = on;
                save_flag("hide_text", on);
            }
            Msg::SetAutostart(on) => match koko_platform::autostart::set_enabled(on) {
                Ok(()) => self.autostart = on,
                Err(e) => self.notice = Some(format!("Could not change start with computer: {e}")),
            },
            Msg::SetUpdates(on) => {
                self.updates = on;
                save_flag("updates", on);
                if on && self.upd == Upd::Idle {
                    return Task::done(Msg::UpdateCheck);
                }
            }
            Msg::UpdateCheck => {
                if self.updates && matches!(self.upd, Upd::Idle | Upd::Current | Upd::Failed(_) | Upd::Available(_)) {
                    self.upd = Upd::Checking;
                    return Task::perform(update::check_async(), Msg::UpdateFound);
                }
            }
            Msg::UpdateFound(r) => match r {
                Ok(Some(f)) => {
                    self.notice = Some(format!("koko {} is out. Open settings to update.", f.version));
                    self.upd = Upd::Available(f);
                }
                Ok(None) => self.upd = Upd::Current,
                Err(e) => self.upd = Upd::Failed(e),
            },
            Msg::UpdateGet => {
                if let Upd::Available(f) = std::mem::replace(&mut self.upd, Upd::Downloading) {
                    return Task::perform(update::download_async(data_dir(), f), Msg::UpdateStaged);
                }
            }
            Msg::UpdateStaged(r) => self.upd = r.map(Upd::Staged).unwrap_or_else(Upd::Failed),
            Msg::SetShape(sh) => return self.set_appearance(Appearance { shape: sh, ..self.ap }),
            Msg::SetAccent(a) => {
                self.accent_in = a.map(hex).unwrap_or_default();
                return self.set_appearance(Appearance { accent: a, ..self.ap });
            }
            Msg::Synced(Some((t, sh, ac))) => {
                let ap = Appearance { theme: DTheme::from_name(&t), shape: Shape::from_name(&sh), accent: parse_hex(&ac) };
                if ap != self.ap {
                    self.accent_in = ap.accent.map(hex).unwrap_or_default();
                    self.set_appearance_local(ap);
                }
            }
            Msg::Synced(None) => {
                // The account has none yet: publish this device's choice so the next device starts from it.
                if self.ap != Appearance::default() {
                    return self.sync_push();
                }
            }
            Msg::AccentIn(v) => {
                if let Some(c) = parse_hex(&v) {
                    if Some(c) != self.ap.accent {
                        self.accent_in = v;
                        return self.set_appearance(Appearance { accent: Some(c), ..self.ap });
                    }
                }
                self.accent_in = v;
            }
            Msg::Resized(s) => {
                self.width = s.width;
                self.height = s.height;
            }
            Msg::Keep => {}
            Msg::Core(ev) => return self.on_event(ev),
            Msg::Input(v) => {
                if let (Some(ch), None, false) = (self.current, self.editing, v.is_empty()) {
                    self.core.typing(ch);
                }
                self.input = v;
                self.selected_msg = None;
                // The @ popup changes the layout above the composer; keep typing in the composer.
                if self.mention_token().is_some() {
                    return iced::widget::operation::focus("composer");
                }
            }
            Msg::PickMention(name) => {
                self.complete_mention(&name);
                return iced::widget::operation::focus("composer");
            }
            Msg::Send => {
                // With the @ popup open, Enter completes the first match instead of sending.
                if self.editing.is_none() {
                    if let Some(first) = self.mention_candidates().into_iter().next() {
                        self.complete_mention(&first);
                        return iced::widget::operation::focus("composer");
                    }
                }
                let (Some(ch), content) = (self.current, self.input.trim().to_string()) else { return Task::none() };
                if content.is_empty() {
                    return Task::none();
                }
                if content.starts_with('/') && self.editing.is_none() {
                    self.input.clear();
                    return self.slash(&content, ch);
                }
                let res = match self.editing.take() {
                    Some(id) => self.core.edit(id, &content),
                    None => self.core.send(ch, &content, self.reply.take()).map(|_| ()),
                };
                match res {
                    Ok(()) => {
                        self.last_sent.insert(ch, content.clone());
                        self.drafts.remove(&ch);
                        self.unread_from = None;
                        self.input.clear();
                        self.reply = None;
                    }
                    Err(e) => self.notice = Some(err(e)),
                }
            }
            // `/file <path>` in the composer. A typed path is the honest first way to attach on a desktop: it needs no
            // file dialog, it works over ssh and in a test harness, and the picker button can come later.
            Msg::Send if self.editing.is_none() && self.input.trim_start().starts_with("/file ") => {
                let rest = self.input.trim_start()["/file ".len()..].trim().to_string();
                if rest.is_empty() {
                    self.notice = Some("give a path after /file".to_string());
                    return Task::none();
                }
                let (Some(ch), core) = (self.current, self.core.clone()) else { return Task::none() };
                self.input.clear();
                return Task::perform(async move { core.send_file(ch, &rest, "").await }, Msg::FileSent);
            }
            Msg::FileSent(Ok(_)) => {}
            Msg::FileSent(Err(e)) => self.notice = Some(err(e)),
            Msg::FileSynced => {}
            Msg::OpenFile(id) => {
                if let Some(a) = self.core.attachment(id) {
                    // A second press once the bytes are here opens it; the first press starts the download.
                    match self.core.file_path(&a) {
                        Some(path) => koko_platform::open::file(&path),
                        None => {
                            // The bytes are not here yet: this press starts the fetch, and the one below opens it when
                            // they land. Saying "try again in a moment" made the person do the app's work, and the
                            // notice then sat there after the file had already arrived.
                            self.pending_open = Some(id);
                            self.notice = Some(format!("fetching {}…", a.name));
                        }
                    }
                }
            }
            Msg::Select(id) => self.selected_msg = if self.selected_msg == Some(id) { None } else { Some(id) },
            Msg::Reply(id) => {
                self.reply = Some(id);
                self.editing = None;
                self.selected_msg = None;
            }
            Msg::Edit(id) => {
                if let Some(m) = self.msgs.iter().find(|m| m.id == id) {
                    self.input = m.content.clone();
                    self.editing = Some(id);
                    self.reply = None;
                    self.selected_msg = None;
                }
            }
            Msg::Delete(id) => {
                self.selected_msg = None;
                if let Err(e) = self.core.delete(id) {
                    self.notice = Some(err(e));
                }
            }
            Msg::CancelCompose => {
                self.editing = None;
                self.reply = None;
                self.input.clear();
            }
            Msg::JumpNewest => {
                if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                    eprintln!("follow: jump to newest, {} unseen while reading", self.new_while_away);
                }
                self.new_while_away = 0;
                // The same state a fresh open sets, because a fresh open is the one landing that is known to be
                // right: the newest page, the window back to its first size, the follow on, and no remembered
                // scroll offset - the band is then computed for the bottom instead of for where the reader was.
                // Scrolling to the end by pixel lands on the height the list had before the jump, and reusing the
                // reply chip's jump restores a relative position and lands at the top; both were measured.
                if let Some(ch) = self.current {
                    self.anchor = true;
                    self.window = WINDOW_STEP;
                    self.scrolled_once = false;
                    self.scroll_off = 0.0;
                    self.msgs = self.core.cached(ch, None, self.window);
                    // The messages that arrived while the reader was away are not in the cache this client holds -
                    // the event says they exist, it does not carry them - so the same page fetch a channel open makes
                    // is what puts the newest message on screen. Without it the list lands at the end of what it had
                    // and the message the pill was counting is the one row it cannot show.
                    let core = self.core.clone();
                    return Task::perform(async move { core.page(ch, None, WINDOW_STEP).await }, Msg::Opened);
                }
                return Task::none();
            }
            Msg::JumpTo(id) => {
                if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                    eprintln!("jump: JumpTo({id}) in_list={}", self.msgs.iter().any(|m| m.id == id));
                }
                if self.msgs.iter().any(|m| m.id == id) {
                    return self.jump_to_loaded(id);
                }
                // Not in the window: search can point at any message, and a capped window would otherwise make an
                // old hit unreachable. Ask the server for the messages either side of it, then jump inside that page.
                if let Some(ch) = self.current {
                    let core = self.core.clone();
                    return Task::perform(async move { core.page_around(ch, id, 40).await.map(|_| id) }, |r| Msg::JumpLoaded(r.unwrap_or(0)));
                }
            }
            Msg::JumpLoaded(0) => {
                if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                    eprintln!("jump: the around page failed to load");
                }
            }
            Msg::JumpLoaded(id) => {
                if let Some(ch) = self.current {
                    // Put the target at the top of the list rather than scrolling to it: the window is rebuilt to the
                    // sixty messages starting at the target, so the first row is the message someone asked for and the
                    // offset is zero. Asking the widget tree where the row is (`Locate`) needs a layout that already
                    // contains it, and a jump by definition changes the layout - which is how it kept landing wrong.
                    self.anchor = false;
                    let want = id;
                    self.msgs = self.core.cached(ch, Some(id + WINDOW_STEP as i64), WINDOW_STEP);
                    self.window = self.msgs.len().max(WINDOW_STEP);
                    if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                        eprintln!(
                            "jump: window rebuilt from the target id={id} msgs={} first={:?} last={:?}",
                            self.msgs.len(),
                            self.msgs.first().map(|m| m.id),
                            self.msgs.last().map(|m| m.id)
                        );
                    }
                    let _ = want;
                    return iced::widget::operation::scroll_to(MSG_LIST, scrollable::AbsoluteOffset { x: None, y: Some(0.0) });
                }
            }
            Msg::JumpNow(id) => return self.jump_to_loaded(id),
            Msg::JumpAt(Some(to)) => {
                // Straight there, not a tween. The tween only advances on `Msg::Tick`, which is subscribed while
                // something else needs it, so a jump could start and then sit at its first frame - which is one of the
                // ways this landed in the wrong place.
                self.scroll_off = to;
                return iced::widget::operation::scroll_to(MSG_LIST, scrollable::AbsoluteOffset { x: None, y: Some(to) });
            }
            Msg::JumpAt(None) => {
                if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                    eprintln!("jump: Locate found no widget for the target");
                }
            }
            Msg::RestoreScroll(Some(y)) => {
                return iced::widget::operation::scroll_to(MSG_LIST, iced::widget::operation::AbsoluteOffset { x: None, y: Some(y) });
            }
            Msg::RestoreScroll(None) => {}
            Msg::DebugScroll(y) => {
                return iced::widget::operation::scroll_to(MSG_LIST, iced::widget::operation::AbsoluteOffset { x: None, y: Some(y) });
            }
            Msg::Scrolled(y, at_bottom) => {
                self.scroll_off = y;
                // Back at the bottom: follow new messages again, and catch up on what arrived while reading.
                if at_bottom {
                    self.new_while_away = 0;
                    if !self.anchor {
                        self.anchor = true;
                        self.refresh_msgs();
                    }
                }
                // `anchor_bottom` puts the view at the bottom after the first layout, and before that lands the offset
                // reads 0 - which looks exactly like the person scrolled to the top. Treating it as that loaded every
                // message in the channel, page after page, and grew `window` until the whole history was drawn. So an
                // offset of 0 counts as the top only once a real scroll has happened in this channel.
                if y > 8.0 && !at_bottom {
                    self.scrolled_once = true;
                    // Away from the bottom: stop following new messages, or the next one yanks the view.
                    self.anchor = false;
                }
                // Scrolling away from the bottom stops the follow, so a new message cannot yank the view.
                if y > 8.0 {
                    self.anchor = false;
                }
                if y <= 2.0 && self.scrolled_once && !self.loading_older && self.window < MAX_WINDOW {
                    if let (Some(ch), Some(first)) = (self.current, self.msgs.first().map(|m| m.id)) {
                        if self.msgs.len() >= self.window {
                            self.loading_older = true;
                            let core = self.core.clone();
                            return Task::perform(async move { core.page(ch, Some(first), WINDOW_STEP).await }, Msg::Older);
                        }
                    }
                }
            }
            Msg::OpenDialog(d) => {
                self.dialog_text.clear();
                self.results.clear();
                self.dm_hits.clear();
                let focus = d != Dialog::Appearance && !matches!(d, Dialog::Invite(_));
                self.back_to = self.settings_origin();
                self.dialog = Some(d);
                if focus {
                    return iced::widget::operation::focus("dialog-input");
                }
            }
            Msg::DialogIn(v) => {
                if self.dialog == Some(Dialog::Search) {
                    self.results = self.core.search(&v, None, self.sel_server, 30);
                }
                let ask = self.dialog == Some(Dialog::NewDm) && !v.trim().trim_start_matches('@').is_empty();
                self.dialog_text = v.clone();
                if ask {
                    let core = self.core.clone();
                    return Task::perform(async move { let h = core.search_users(&v).await; (v, h) }, |(q, h)| Msg::DmHits(q, h));
                }
                self.dm_hits.clear();
            }
            Msg::DmHits(q, h) => {
                if q == self.dialog_text {
                    self.dm_hits = h;
                }
            }
            Msg::OpenDialogPrefill(d, text) => {
                self.dialog_text = text;
                self.back_to = self.settings_origin();
                self.dialog = Some(d);
                return iced::widget::operation::focus("dialog-input");
            }
            Msg::OpenSettings(sid) => {
                if let Some(s) = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == sid)) {
                    self.set_name = s.name.clone();
                    match &s.icon {
                        Some(i) => {
                            self.set_letter = i.letter.clone();
                            self.set_font = ICON_FONTS.iter().copied().find(|f| *f == i.font).unwrap_or("sans");
                            self.set_fg = i.fg.clone();
                            self.set_bg = i.bg.clone();
                        }
                        None => {
                            self.set_letter = s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                            self.set_font = "sans";
                            self.set_fg = "#ffffff".into();
                            self.set_bg = "#3a4a6a".into();
                        }
                    }
                    self.back_to = None;
                    self.dialog = Some(Dialog::ServerSettings(sid));
                }
            }
            Msg::SetName(v) => self.set_name = v,
            Msg::SetLetter(v) => self.set_letter = v.chars().last().map(|c| c.to_string()).unwrap_or_default(),
            Msg::SetFont(f) => self.set_font = f,
            Msg::SetFg(v) => self.set_fg = v,
            Msg::SetBg(v) => self.set_bg = v,
            Msg::ClearIcon(sid) => {
                let core = self.core.clone();
                return Task::perform(async move { core.update_server(sid, None, Some(None)).await }, Msg::Done);
            }
            Msg::SaveSettings(sid) => {
                let icon = ServerIcon { letter: self.set_letter.clone(), font: self.set_font.into(), fg: self.set_fg.trim().to_lowercase(), bg: self.set_bg.trim().to_lowercase() };
                let name = self.set_name.trim().to_string();
                let core = self.core.clone();
                self.dialog = None;
                return Task::perform(async move { core.update_server(sid, Some(name), Some(Some(icon))).await }, Msg::Done);
            }
            Msg::PickDm(name) => {
                self.dialog = None;
                let core = self.core.clone();
                return Task::perform(async move { core.open_dm(&name).await }, Msg::Dm);
            }
            Msg::DialogCancel => self.close_dialog(),
            Msg::MsgMenu(m) => {
                self.msg_menu = m;
                self.menu_at = pointer();
            }
            Msg::CopyText(t) => {
                self.msg_menu = None;
                return iced::clipboard::write(t);
            }
            Msg::ClearSelect => self.selected_msg = None,
            Msg::DismissNotice => {
                self.notice = None;
                self.notice_since = None;
            }
            // Answered at the top of this function.
            Msg::TrayInit | Msg::Tray(_) | Msg::CloseRequested(_) => {}
            // Esc closes the topmost layer: member card, then dialog, then the error toast.
            Msg::Escape => {
                if self.cat_menu.is_some() {
                    self.cat_menu = None;
                } else if self.msg_menu.is_some() {
                    self.msg_menu = None;
                } else if self.member_menu.is_some() {
                    self.member_menu = None;
                } else if self.dialog.is_some() {
                    self.close_dialog();
                } else if self.notice.is_some() {
                    self.notice = None;
                    self.notice_since = None;
                } else if self.selected_msg.is_some() {
                    self.selected_msg = None;
                }
            }
            Msg::NewInvite(sid) => {
                let core = self.core.clone();
                return Task::perform(async move { core.create_invite(sid).await }, Msg::Invite);
            }
            Msg::Invite(r) => match r {
                Ok(code) => self.dialog = Some(Dialog::Invite(code)),
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::DialogOk => {
                if let Some(Dialog::DeleteChannel(cid)) = self.dialog {
                    self.close_dialog();
                    let core = self.core.clone();
                    return Task::perform(async move { core.delete_channel(cid).await }, Msg::Done);
                }
                if let Some(Dialog::LeaveServer(sid)) = self.dialog {
                    self.dialog = None;
                    self.back_to = None;
                    let core = self.core.clone();
                    return Task::perform(async move { core.leave_server(sid).await }, Msg::Done);
                }
                if let Some(Dialog::DeleteServer(sid)) = self.dialog {
                    let name = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == sid)).map(|s| s.name.clone()).unwrap_or_default();
                    if self.dialog_text != name {
                        return Task::none();
                    }
                    self.dialog = None;
                    self.back_to = None;
                    let core = self.core.clone();
                    return Task::perform(async move { core.delete_server(sid, &name).await }, Msg::Done);
                }
                let v = self.dialog_text.trim().to_string();
                if v.is_empty() {
                    return Task::none();
                }
                let v = if matches!(self.dialog, Some(Dialog::NewDm)) { v.trim_start_matches('@').to_string() } else { v };
                let core = self.core.clone();
                let back = self.back_to.take();
                let task = match self.dialog.take() {
                    Some(Dialog::NewServer) => Task::perform(async move { core.create_server(&v).await.map(|_| ()) }, Msg::Done),
                    Some(Dialog::JoinServer) => Task::perform(async move { core.join_server(&v).await.map(|_| ()) }, Msg::Done),
                    Some(Dialog::NewChannel(sid)) => Task::perform(async move { core.create_channel(sid, &v).await.map(|_| ()) }, Msg::Done),
                    Some(Dialog::NewCategory(sid)) => Task::perform(async move { core.create_category(sid, &v).await }, Msg::Done),
                    Some(Dialog::RenameCategory(id)) => Task::perform(async move { core.rename_category(id, &v).await }, Msg::Done),
                    Some(Dialog::RenameChannel(cid)) => Task::perform(async move { core.rename_channel(cid, &v).await }, Msg::Done),
                    Some(Dialog::NewDm) => Task::perform(async move { core.open_dm(&v).await }, Msg::Dm),
                    other => {
                        self.dialog = other;
                        self.back_to = back;
                        return Task::none();
                    }
                };
                self.dialog = back.map(Dialog::ServerSettings);
                return task;
            }
            Msg::Cmd(r) => self.notice = Some(r.unwrap_or_else(|e| e)),
            Msg::JoinCode(code) => {
                let core = self.core.clone();
                return Task::perform(async move { core.join_server(&code).await.map(|_| ()) }, Msg::Done);
            }
            Msg::Done(r) => {
                if let Err(e) = r {
                    self.notice = Some(err(e));
                }
            }
            Msg::Dm(r) => match r {
                Ok(ch) => {
                    self.sel_server = None;
                    self.state = self.core.state();
                    return self.open(ch);
                }
                Err(e) => self.notice = Some(err(e)),
            },
            Msg::Admin(sid, name, admin) => {
                let core = self.core.clone();
                return Task::perform(async move { core.set_admin(sid, &name, admin).await }, Msg::Done);
            }
            Msg::DeleteCategory(id) => {
                let core = self.core.clone();
                return Task::perform(async move { core.delete_category(id).await }, Msg::Done);
            }
            Msg::CategoryMenu(c) => {
                self.cat_menu = c;
                self.menu_at = pointer();
            }
            Msg::SetCategory(cid, cat) => {
                self.cat_menu = None;
                let core = self.core.clone();
                return Task::perform(async move { core.set_channel_category(cid, cat).await }, Msg::Done);
            }
            Msg::Kick(sid, name) => {
                let core = self.core.clone();
                return Task::perform(async move { core.kick(sid, &name).await }, Msg::Done);
            }
            Msg::AppearancePushed(ok) => self.ap_sync_failed = !ok,
            Msg::Tick => {
                if self.notice_since.is_some_and(|t| t.elapsed() > NOTICE_TTL) && self.signed_in {
                    self.notice = None;
                    self.notice_since = None;
                }
                self.typing.retain(|(_, _, t)| t.elapsed() < TYPING_TTL);
                self.hl.settle();
                if self.jumping {
                    let y = self.jump.value();
                    self.jumping = self.jump.running();
                    self.jump.settle();
                    return iced::widget::operation::scroll_to(MSG_LIST, scrollable::AbsoluteOffset { x: None, y: Some(y) });
                }
            }
            Msg::Link(l) => {
                if l.starts_with("http") {
                    koko_platform::open::url(&l);
                    return Task::none();
                }
                return self.update_inner(Msg::MemberMenu(Some(l)));
            }
            Msg::MemberMenu(m) => {
                self.member_info = None;
                let ask = m.clone().zip(self.sel_server);
                self.member_menu = m;
                if let Some((name, sid)) = ask {
                    let core = self.core.clone();
                    return Task::perform(async move { core.member_info(sid, &name).await }, Msg::Info);
                }
            }
            Msg::Info(r) => {
                let want = self.member_menu.clone();
                match r {
                    Ok(i) if want.as_deref() == Some(i.username.as_str()) => self.member_info = Some(Ok(i)),
                    Ok(_) => {}
                    Err(e) => self.member_info = Some(Err(err(e))),
                }
            }
            Msg::CopyName(n) => return iced::clipboard::write(n),
            Msg::ToggleChannels => {
                self.chan_open = !self.chan_open;
                self.save_panels();
            }
            Msg::GripDown(g) => self.drag = Some(g),
            Msg::GripMove(pt) => match self.drag {
                Some(Grip::Channels) => self.chan_w = (pt.x - SIZE_RAIL - GRIP_W / 2.0).clamp(PANEL_MIN, PANEL_MAX),
                Some(Grip::Members) => self.mem_w = (self.width - pt.x - GRIP_W / 2.0).clamp(PANEL_MIN, PANEL_MAX),
                None => {}
            },
            Msg::GripUp => {
                if self.drag.take().is_some() {
                    self.save_panels();
                }
            }
            Msg::GripCollapse(g) => {
                self.drag = None;
                match g {
                    Grip::Channels => self.chan_open = false,
                    Grip::Members => self.members_open = false,
                }
                self.save_panels();
            }
            Msg::MessageUser(name) => {
                self.member_menu = None;
                let core = self.core.clone();
                return Task::perform(async move { core.open_dm(&name).await }, Msg::Dm);
            }
        }
        Task::none()
    }

    fn on_event(&mut self, ev: Event) -> Task<Msg> {
        match ev {
            Event::Connected => {
                self.online = true;
                self.notice = None;
            }
            Event::Disconnected => self.online = false,
            Event::SignedOut { reason } => {
                self.signed_in = false;
                self.state = None;
                self.current = None;
                self.sel_server = None;
                self.msgs.clear();
                self.pane = Pane::Channels;
                self.notice = Some(reason);
            }
            Event::StateChanged => {
                self.state = self.core.state();
                // A channel deleted elsewhere stays open, saying so. Dropping the selection instead left an empty
                // pane and a toast: the person lost the paragraph they had just written and had nothing to read.
                // The composer goes (view side, through `channel_exists`), so nothing can be typed into it.
                if let (Some(cur), Some(st)) = (self.current, &self.state) {
                    let known = st.servers.iter().flat_map(|s| s.channels.iter()).chain(st.dms.iter()).any(|c| c.id == cur);
                    if !known {
                        // Whatever is in the composer belongs to this channel, and this channel is gone. Move it
                        // out of the box rather than let it travel to the next channel opened.
                        if !self.input.trim().is_empty() {
                            self.drafts.insert(cur, std::mem::take(&mut self.input));
                        }
                        self.msgs.clear();
                        self.reply = None;
                        self.editing = None;
                    }
                }
                return Task::batch([self.first_channel(), self.sync_pull()]);
            }
            Event::MessagesChanged { channel_id } => {
                // A fetch that was waiting on a press: the bytes are here now, so open what the person asked for and
                // take the notice away. `file_path` is what starts a fetch, so it is only called here on a press that
                // is still pending - not on every message event.
                if let Some(id) = self.pending_open {
                    if let Some(a) = self.core.attachment(id) {
                        match self.core.file_path(&a) {
                            Some(path) => {
                                self.pending_open = None;
                                self.notice = None;
                                if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                                    eprintln!("open: file id={id} after the fetch, {}", path.display());
                                }
                                koko_platform::open::file(&path);
                            }
                            None => {}
                        }
                    } else {
                        self.pending_open = None;
                    }
                }
                if channel_id == 0 || Some(channel_id) == self.current {
                    // Only follow the newest messages while the person is at the bottom. A refresh re-reads the newest
                    // page, so doing it while someone is reading history throws their view away - which is what a
                    // message arriving used to do.
                    if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                        let newest = self.core.cached(self.current.unwrap_or(0), None, 1).first().map(|m| m.id);
                        eprintln!("event: MessagesChanged channel={channel_id} newest={newest:?} anchor={} -> {}", self.anchor, if self.anchor { "followed the newest page" } else { "view left where it was" });
                    }
                    if self.anchor {
                        self.refresh_msgs();
                    } else {
                        // Count messages, not events. A message event also fires for a read receipt or a state
                        // refresh, and a pill that says "1 new message" when nothing arrived is the same fault as a
                        // button that does nothing. The count is how many messages the cache holds above the newest
                        // one this client had seen while it was following.
                        let newest = self.core.cached(self.current.unwrap_or(0), None, 1).first().map(|m| m.id);
                        if let (Some(n), Some(seen)) = (newest, self.newest_seen) {
                            if n > seen {
                                self.new_while_away = self.msgs.iter().filter(|m| m.id > seen).count().max(1);
                            }
                        }
                    }
                }
            }
            Event::Notify { author, content, .. } => {
                if self.notify {
                    let (title, body) = koko_platform::notify::text(&author, &content, self.hide_text);
                    koko_platform::notify::show(&title, &body);
                }
            }
            Event::OutboxChanged { .. } | Event::ChannelRead { .. } => {}
            Event::Typing { channel_id, username } => {
                self.typing.retain(|(c, u, _)| !(*c == channel_id && *u == username));
                self.typing.push((channel_id, username, Instant::now()));
            }
            // The views read `Core::user_online` on every draw, so the event only has to trigger one.
            Event::PresenceChanged => {}
            Event::SendFailed { channel_id, message, .. } => {
                // The core takes a refused message out of the outbox either way, so the words have to come back
                // or a paragraph is gone. Only into the composer of the channel they were written in, and only
                // when the composer is empty, so a draft typed since then is never overwritten.
                // Only into a composer that can still send: if the channel is gone the words would sit in
                // whichever channel the app fell back to, one keystroke from going somewhere they were never
                // meant for. Android shows them on the screen of the dead channel instead; the desktop has one
                // composer, so it says what happened and keeps nothing.
                let still_there = self.state.as_ref().is_some_and(|st| {
                    st.dms.iter().any(|c| c.id == channel_id) || st.servers.iter().any(|s| s.channels.iter().any(|c| c.id == channel_id))
                });
                if still_there {
                    if let Some(words) = self.last_sent.remove(&channel_id) {
                        if self.current == Some(channel_id) && self.input.trim().is_empty() {
                            self.input = words;
                        }
                    }
                }
                // A gone channel keeps the words in `last_sent`: there is no composer to give them back to, so the
                // screen shows them under the reason instead.
                self.notice = Some(if still_there { format!("Message not sent: {message}") } else { "Message not sent: this channel is gone".to_string() });
            }
            // A refusal that is not about the session. The core already turned the server's fragment into a
            // sentence, so this is the whole of what the person needs to see.
            Event::Refused { message } => {
                self.notice = Some(message);
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Msg> {
        let mut subs = vec![iced::window::close_requests().map(Msg::CloseRequested), iced::window::resize_events().map(|(_, s)| Msg::Resized(s)), Subscription::run_with(CoreKey(self.core.clone()), core_events).map(Msg::Core)];
        #[cfg(any(windows, target_os = "macos"))]
        if self.tray_on {
            subs.push(Subscription::run(crate::tray::events).map(Msg::Tray));
        }
        #[cfg(target_os = "linux")]
        subs.push(Subscription::run(crate::tray::events).map(Msg::Tray));
        if self.updates && update::current().is_some() {
            subs.push(iced::time::every(Duration::from_secs(24 * 60 * 60)).map(|_| Msg::UpdateCheck));
        }
        // Test-only: `KOKO_SCROLL_TEST=1` scrolls the list down and then back to the top through iced's own
        // scrollable, so the harness can prove that older history still loads when a person scrolls there. It drives
        // the same path a wheel event does, which a synthetic X11 wheel event did not reach.
        if std::env::var_os("KOKO_SCROLL_TEST").is_some() {
            subs.push(Subscription::run(scroll_test_events).map(Msg::DebugScroll));
        }
        // Test-only: `KOKO_JUMP_TEST=<message id>` asks for a jump to that id once the window has laid out, so the
        // harness can prove the jump path without depending on where a chip lands under the pointer.
        if std::env::var_os("KOKO_JUMP_TEST").is_some() {
            subs.push(Subscription::run(jump_test_events).map(Msg::JumpTo));
        }
        if !self.typing.is_empty() || (self.notice.is_some() && self.signed_in) {
            subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Msg::Tick));
        }
        // Frame ticks exist only while the highlight is moving. At rest nothing wakes the UI.
        if self.hl.running() || self.jumping {
            subs.push(iced::time::every(Duration::from_millis(16)).map(|_| Msg::Tick));
        }
        // listen_with sees every event, including Escape pressed while a text input has focus (which captures it).
        subs.push(iced::event::listen_with(|ev, _status, _window| match ev {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                POINTER[0].store(position.x.to_bits(), std::sync::atomic::Ordering::Relaxed);
                POINTER[1].store(position.y.to_bits(), std::sync::atomic::Ordering::Relaxed);
                None
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. }) => Some(Msg::Escape),
            // Ctrl+K search, Ctrl+, appearance, Alt+Up / Alt+Down previous and next channel.
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                use iced::keyboard::{key::Named, Key};
                match key.as_ref() {
                    Key::Character("k") if modifiers.command() => Some(Msg::OpenDialog(Dialog::Search)),
                    Key::Character(",") if modifiers.command() => Some(Msg::OpenDialog(Dialog::Appearance)),
                    Key::Named(Named::ArrowUp) if modifiers.alt() => Some(Msg::CycleChannel(-1)),
                    Key::Named(Named::ArrowDown) if modifiers.alt() => Some(Msg::CycleChannel(1)),
                    _ => None,
                }
            }
            _ => None,
        }));
        Subscription::batch(subs)
    }
}

/// Last pointer position, written by the event filter so tracking it never wakes the UI.
static POINTER: [std::sync::atomic::AtomicU32; 2] = [std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0)];

fn pointer() -> Point {
    use std::sync::atomic::Ordering::Relaxed;
    Point::new(f32::from_bits(POINTER[0].load(Relaxed)), f32::from_bits(POINTER[1].load(Relaxed)))
}

/// Forwards core events into iced. A lagging receiver only means a burst; the UI re-reads the cache.
fn core_events(key: &CoreKey) -> impl iced::futures::Stream<Item = Event> {
    let mut rx = key.0.subscribe();
    // The core may have connected before this subscription started; a missed Connected would leave the offline marker up.
    let already_online = key.0.is_online();
    iced::stream::channel(64, async move |mut out: iced::futures::channel::mpsc::Sender<Event>| {
        use iced::futures::SinkExt;
        if already_online {
            let _ = out.send(Event::Connected).await;
        }
        loop {
            match rx.recv().await {
                Ok(e) => {
                    if out.send(e).await.is_err() {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    let _ = out.send(Event::MessagesChanged { channel_id: 0 }).await;
                    let _ = out.send(Event::StateChanged).await;
                }
                Err(_) => return,
            }
        }
    })
}

// ---------------------------------------------------------------- views


fn flat(c: Color) -> Option<Background> {
    Some(Background::Color(c))
}

fn fill(c: Color) -> container::Style {
    container::Style { background: flat(c), ..Default::default() }
}

fn lighten(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// One button look for the whole app: no border, fill on hover, radius from the tokens.
fn btn_style(p: &'static Palette, selected: bool, accent: bool, radius: f32, st: button::Status) -> button::Style {
    let hover = matches!(st, button::Status::Hovered | button::Status::Pressed);
    let pressed = matches!(st, button::Status::Pressed);
    let (bgc, tc) = if accent {
        (Some(if hover { mix(p.accent, p.ink, 0.9) } else { p.accent }), p.on_accent)
    } else if selected || hover {
        (Some(if selected { p.highlight } else { p.surface2 }), p.ink)
    } else {
        (None, p.ink2)
    };
    let _ = pressed;
    button::Style { background: bgc.map(Background::Color), text_color: tc, border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }
}

fn field_style(p: &'static Palette, st: text_input::Status) -> text_input::Style {
    let focused = matches!(st, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(p.surface2),
        border: Border { radius: r_md().into(), width: if focused { 2.0 } else { 0.0 }, color: p.accent },
        icon: p.ink2,
        placeholder: p.ink3,
        value: p.ink,
        selection: lighten(p.accent, 0.35),
    }
}

fn bare_field_style(p: &'static Palette, _st: text_input::Status) -> text_input::Style {
    text_input::Style { background: Background::Color(Color::TRANSPARENT), border: Border { radius: r_md().into(), width: 0.0, color: Color::TRANSPARENT }, icon: p.ink2, placeholder: p.ink3, value: p.ink, selection: lighten(p.accent, 0.35) }
}

impl App {
    /// The server whose settings are open right now, so a dialog launched from there can return to it.
    fn settings_origin(&self) -> Option<i64> {
        match self.dialog {
            Some(Dialog::ServerSettings(sid)) => Some(sid),
            _ => None,
        }
    }

    /// Closes the dialog, going back to server settings when it was opened from there.
    fn close_dialog(&mut self) {
        self.dialog = self.back_to.take().map(Dialog::ServerSettings);
    }

    fn touch(&self) -> bool {
        self.layout() == Layout::Phone
    }

    fn row_h(&self) -> f32 {
        if self.touch() { SIZE_TOUCH } else { 30.0 }
    }

    /// Icon-only button with a tooltip that doubles as its label.
    fn ibtn<'a>(&self, glyph: &'static [u8], tip: &'static str, on: Option<Msg>) -> Element<'a, Msg> {
        self.ibtn_at(glyph, tip, on, tooltip::Position::Bottom)
    }

    fn ibtn_at<'a>(&self, glyph: &'static [u8], tip: &'static str, on: Option<Msg>, pos: tooltip::Position) -> Element<'a, Msg> {
        let p = self.pal();
        let side = if self.touch() { SIZE_TOUCH } else { 32.0 };
        let b = button(container(icon(glyph, SIZE_ICON, p.ink2)).center(Fill)).on_press_maybe(on).width(side).height(side).padding(0).style(move |_, s| btn_style(p, false, false, r_md(), s));
        self.tip_at(b.into(), tip, pos)
    }

    fn pbtn<'a>(&self, glyph: &'static [u8], tip: &'static str, on: Option<Msg>) -> Element<'a, Msg> {
        let p = self.pal();
        let side = if self.touch() { SIZE_TOUCH } else { 36.0 };
        let b = button(container(icon(glyph, SIZE_ICON, p.on_accent)).center(Fill)).on_press_maybe(on).width(side).height(side).padding(0).style(move |_, s| btn_style(p, false, true, r_md(), s));
        self.tip(b.into(), tip)
    }

    fn tip<'a>(&self, content: Element<'a, Msg>, tip: impl ToString) -> Element<'a, Msg> {
        self.tip_at(content, tip, tooltip::Position::Bottom)
    }

    /// Tooltip in the theme's own colors. Callers near a window edge pick the side that keeps the label and
    /// the control it describes visible: Top for the footer and composer, Right for the server rail.
    /// Cut a label to the width it has, not to a fixed number of characters: a name the server allows (48 for a
    /// channel, 32 for a person) can be longer than the panel, and the panel can be dragged. Returns the label to
    /// draw and whether anything was cut, so the caller can put the whole name on a tooltip when it was.
    fn cut_to_width(&self, label: &str, avail: f32) -> (String, bool) {
        let room = ((avail / GLYPH_W).floor() as usize).max(4);
        if label.chars().count() <= room {
            (label.to_string(), false)
        } else {
            (format!("{}…", label.chars().take(room - 1).collect::<String>()), true)
        }
    }

    fn tip_at<'a>(&self, content: Element<'a, Msg>, tip: impl ToString, pos: tooltip::Position) -> Element<'a, Msg> {
        let p = self.pal();
        tooltip(content, text(tip.to_string()).size(TEXT_SM).color(p.ink), pos)
            .gap(6)
            .padding(6)
            .style(move |_| container::Style {
                background: flat(p.surface2),
                border: Border { radius: r_sm().into(), width: 1.0, color: p.line },
                shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 2.0), blur_radius: 8.0 },
                ..Default::default()
            })
            .into()
    }

    fn view(&self) -> Element<'_, Msg> {
        let p = self.pal();
        // A saved session whose state has not loaded yet. Showing the sign-in form here would be wrong.
        if self.signed_in && self.state.is_none() {
            let splash = column![text("koko").size(TEXT_XL).color(p.ink), text("restoring your session").size(TEXT_SM).color(p.ink3)].spacing(SPACE_2).align_x(iced::Center);
            return container(splash).width(Fill).height(Fill).align_x(iced::Center).align_y(iced::alignment::Vertical::Center).style(move |_| fill(p.bg)).into();
        }
        if !self.signed_in || self.state.is_none() {
            return container(self.view_login()).width(Fill).height(Fill).style(move |_| fill(p.bg)).into();
        }
        let mut layers: Vec<Element<Msg>> = vec![container(self.view_main()).width(Fill).height(Fill).style(move |_| fill(p.bg)).into()];
        if let Some(n) = &self.notice {
            let toast = container(
                row![icon(ALERT, SIZE_ICON, p.bg), text(n.clone()).size(TEXT_BASE).color(p.bg), button(icon(CLOSE, SIZE_ICON, p.bg)).on_press(Msg::DismissNotice).padding(4).style(move |_, st| button::Style { background: matches!(st, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(Color { a: 0.18, ..p.bg })), border: Border { radius: r_sm().into(), ..Default::default() }, ..Default::default() })]
                    .spacing(SPACE_3)
                    .align_y(iced::Center),
            )
            .padding([SPACE_2, SPACE_3])
            .style(move |_| container::Style { background: flat(p.danger), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() });
            // Over the message list, not over the composer: a notice about a message that did not send was
            // covering the words it was telling the person about.
            let lift = if self.current.is_some() { 46.0 } else { 0.0 };
            layers.push(container(toast).width(Fill).height(Fill).align_x(iced::Center).align_y(iced::alignment::Vertical::Bottom).padding(iced::Padding { top: SPACE_4, right: SPACE_4, bottom: SPACE_4 + lift, left: SPACE_4 }).into());
        }
        if let Some(name) = &self.member_menu {
            layers.push(self.view_member_menu(name));
        }
        if let Some(id) = self.msg_menu {
            layers.push(self.view_msg_menu(id));
        }
        if let Some(d) = &self.dialog {
            layers.push(self.view_dialog(d));
        }
        if let Some(cid) = self.cat_menu {
            layers.push(self.view_category_menu(cid));
        }
        stack(layers).into()
    }

    fn view_login(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let field = |ph: &'static str, v: &str, f: fn(String) -> Msg| text_input(ph, v).on_input(f).on_submit(Msg::Submit).padding(12).size(TEXT_MD).style(move |_, s| field_style(p, s));
        let label = if self.registering { "create account" } else { "sign in" };
        let mut form = column![
            row![icon(HASH, 24.0, p.accent), text("koko").size(TEXT_XL).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center),
            text("from \"coucou\", a friendly French hello").size(TEXT_SM).color(p.ink2),
            text(label).size(TEXT_BASE).color(p.ink2),
            field("server address", &self.server_in, Msg::ServerIn),
            field("username", &self.user_in, Msg::UserIn),
            text_input("password", &self.pass_in).on_input(Msg::PassIn).on_submit(Msg::Submit).secure(true).padding(12).size(TEXT_MD).style(move |_, s| field_style(p, s)),
        ]
        .spacing(SPACE_3)
        .max_width(360);
        if self.registering {
            form = form.push(text(format!("{}-{} characters: a-z 0-9 _ . -   password {}+", koko_core::USERNAME_MIN, koko_core::USERNAME_MAX, koko_core::PASSWORD_MIN)).size(TEXT_XS).color(p.ink2));
        }
        if let Some(n) = &self.notice {
            form = form.push(text(n.clone()).size(TEXT_SM).color(p.danger));
        }
        let go = if self.busy { "please wait" } else { label };
        let primary = button(container(row![icon(JOIN, SIZE_ICON, p.on_accent), text(go).size(TEXT_MD)].spacing(SPACE_2).align_y(iced::Center)).center(Fill))
            .on_press_maybe((!self.busy).then_some(Msg::Submit))
            .padding([0.0, SPACE_4])
            .height(SIZE_TOUCH)
            .width(Fill)
            .style(move |_, s| btn_style(p, false, true, r_md(), s));
        let (q, act) = if self.registering { ("have an account?", "sign in") } else { ("new here?", "create an account") };
        let toggle = button(container(row![text(q).size(TEXT_SM).color(p.ink2), text(act).size(TEXT_SM).color(p.accent)].spacing(SPACE_1)).center_x(Fill))
            .on_press(Msg::ToggleRegister)
            .width(Fill)
            .padding([SPACE_2, 0.0])
            .style(move |_, st| btn_style(p, false, false, r_md(), st));
        form = form.push(primary).push(toggle);
        container(form).center(Fill).padding(SPACE_4).into()
    }

    /// A list row. The selection highlight is drawn once, behind the list, and slides (see `hl`).
    fn item<'a>(&self, glyph: &'static [u8], label: String, selected: bool, unread: i64, mention: bool, on: Msg) -> Element<'a, Msg> {
        self.item_with(glyph, label, selected, unread, mention, None, on)
    }

    /// A small dot: green when the user has a live socket, grey when not.
    fn presence_dot<'a>(&self, online: bool) -> Element<'a, Msg> {
        let p = self.pal();
        let col = if online { p.ok } else { p.ink3 };
        container(space()).width(8).height(8).style(move |_| container::Style { background: flat(col), border: Border { radius: 4.0.into(), ..Default::default() }, ..Default::default() }).into()
    }

    #[allow(clippy::too_many_arguments)]
    fn item_with<'a>(&self, glyph: &'static [u8], label: String, selected: bool, unread: i64, mention: bool, presence: Option<bool>, on: Msg) -> Element<'a, Msg> {
        let p = self.pal();
        let h = self.row_h();
        let tint = if selected || unread > 0 { p.ink } else { p.ink2 };
        // A name the server allows can be longer than the panel (48 characters for a channel, 32 for a person), and
        // the panel is resizable, so no character budget is right for every width. Cut the label with an ellipsis so
        // it reads as cut rather than broken, and keep the whole name on the row's tooltip - a name nobody can read
        // in full is a name two channels can share.
        // What is left of the panel once the glyph, the spacing, the row padding and a badge are taken out.
        let row_avail = self.chan_w.clamp(PANEL_MIN, PANEL_MAX) - (SIZE_ICON + SPACE_2 + SPACE_3 * 2.0 + 14.0);
        let (shown, cut) = self.cut_to_width(&label, row_avail);
        let mut r = row![icon(glyph, SIZE_ICON, tint), text(shown).size(TEXT_BASE).color(tint).font(if unread > 0 { MEDIUM } else { FAMILY }).width(Fill).wrapping(text::Wrapping::None)].spacing(SPACE_2).height(Fill).align_y(iced::Center);
        if let Some(on) = presence {
            r = r.push(self.presence_dot(on));
        }
        if unread > 0 && mention {
            r = r.push(container(text(unread.to_string()).size(TEXT_XS).color(p.bg)).padding([0.0, 5.0]).style(move |_| container::Style { background: flat(p.mention), border: Border { radius: 9.0.into(), ..Default::default() }, ..Default::default() }));
        } else if unread > 0 {
            r = r.push(container(space()).width(6).height(6).style(move |_| container::Style { background: flat(p.ink), border: Border { radius: 3.0.into(), ..Default::default() }, ..Default::default() }));
        }
        let row: Element<Msg> = button(r).on_press(on).width(Fill).height(h).padding([0.0, SPACE_3]).style(move |_, s| {
            let mut st = btn_style(p, false, false, r_row(), s);
            if selected {
                st.background = None;
            }
            st
        }).into();
        if cut { self.tip_at(row, label, tooltip::Position::Right) } else { row }
    }

    fn rail(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let tile = move |glyph: &'static [u8], tint: Color, tip: String, sel: bool, dot: bool, on: Msg| -> Element<'_, Msg> {
            let b = button(container(icon(glyph, 22.0, tint)).center(Fill))
                .on_press(on)
                .width(40)
                .height(40)
                .padding(0)
                .style(move |_, s| {
                    let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
                    let radius = if sel { r_lg().min(20.0) } else if hover { r_lg() } else { r_md() };
                    button::Style { background: flat(mix(tint, p.surface2, if sel { 0.3 } else { 0.18 })), border: Border { radius: radius.into(), ..Default::default() }, ..Default::default() }
                });
            let t: Element<Msg> = if dot { stack![b, container(container(space()).width(8).height(8).style(move |_| container::Style { background: flat(p.mention), border: Border { radius: 4.0.into(), ..Default::default() }, ..Default::default() })).width(40).height(40).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Top)].into() } else { b.into() };
            self.tip_at(t, tip, tooltip::Position::Right)
        };
        let mut c = Column::new().spacing(SPACE_2).padding([SPACE_3, 8.0]).align_x(iced::Center);
        let dm_unread: i64 = self.state.as_ref().map(|s| s.dms.iter().map(|d| d.unread).sum()).unwrap_or(0);
        c = c.push(tile(DM, p.ink2, "direct messages".into(), self.sel_server.is_none(), dm_unread > 0, Msg::SelServer(None)));
        if let Some(st) = &self.state {
            for s in &st.servers {
                let unread: i64 = s.channels.iter().map(|c| c.unread).sum();
                let (g, u) = slot(&s.name);
                if let Some(ic) = &s.icon {
                    let sel = self.sel_server == Some(s.id);
                    let t = button(server_tile(ic, 40.0, p)).on_press(Msg::SelServer(Some(s.id))).padding(0).style(move |_, st| {
                        let hover = matches!(st, button::Status::Hovered | button::Status::Pressed);
                        button::Style { background: None, border: Border { radius: r_md().into(), width: if sel || hover { 2.0 } else { 0.0 }, color: if sel { p.accent } else { p.line } }, ..Default::default() }
                    });
                    c = c.push(self.tip_at(t.into(), s.name.clone(), tooltip::Position::Right));
                } else {
                    c = c.push(tile(GLYPHS[g], p.users[u], s.name.clone(), self.sel_server == Some(s.id), unread > 0, Msg::SelServer(Some(s.id))));
                }
            }
        }
        c = c.push(tile(PLUS, p.ink2, "create a server".into(), false, false, Msg::OpenDialog(Dialog::NewServer)));
        c = c.push(tile(JOIN, p.ink2, "join with a code".into(), false, false, Msg::OpenDialog(Dialog::JoinServer)));
        let theme_btn = self.ibtn_at(SETTINGS, "settings", Some(Msg::OpenDialog(Dialog::Appearance)), tooltip::Position::Top);
        container(column![scrollable(c).height(Fill), container(theme_btn).padding(SPACE_2)].align_x(iced::Center)).width(SIZE_RAIL).height(Fill).style(move |_| fill(p.surface)).into()
    }

    /// Row index of the open channel inside the visible channel or DM list, if any.
    fn hl_index(&self) -> Option<usize> {
        let cur = self.current?;
        match (self.sel_server, self.server()) {
            (Some(_), Some(s)) => {
                // Rows are listed uncategorised first, then each category's header followed by its channels, all one row high.
                let known = |k: Option<i64>| k.is_some_and(|k| s.categories.iter().any(|x| x.id == k));
                let mut at = 0;
                for c in s.channels.iter().filter(|c| !known(c.category)) {
                    if c.id == cur {
                        return Some(at);
                    }
                    at += 1;
                }
                for cat in s.categories.iter().rev() {
                    at += 1;
                    for c in s.channels.iter().filter(|c| c.category == Some(cat.id)) {
                        if c.id == cur {
                            return Some(at);
                        }
                        at += 1;
                    }
                }
                None
            }
            _ => self.state.as_ref()?.dms.iter().position(|c| c.id == cur),
        }
    }

    fn channel_list(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let h = self.row_h();
        let mut head = Column::new().spacing(SPACE_1).padding([SPACE_3, SPACE_2]);
        if phone {
            // The rail is hidden on phones, so servers become a scrolling row of tiles.
            let mut tiles = row![].spacing(SPACE_2);
            let mk = |glyph: &'static [u8], tint: Color, sel: bool, on: Msg| -> Element<'_, Msg> {
                button(container(icon(glyph, 22.0, tint)).center(Fill)).on_press(on).width(SIZE_TOUCH).height(SIZE_TOUCH).padding(0).style(move |_, _| button::Style { background: flat(mix(tint, p.surface2, if sel { 0.3 } else { 0.18 })), border: Border { radius: (if sel { SIZE_TOUCH / 2.0 } else { r_md() }).into(), ..Default::default() }, ..Default::default() }).into()
            };
            tiles = tiles.push(mk(DM, p.ink2, self.sel_server.is_none(), Msg::SelServer(None)));
            if let Some(st) = &self.state {
                for s in &st.servers {
                    let (g, u) = slot(&s.name);
                    tiles = tiles.push(mk(GLYPHS[g], p.users[u], self.sel_server == Some(s.id), Msg::SelServer(Some(s.id))));
                }
            }
            tiles = tiles.push(mk(PLUS, p.ink2, false, Msg::OpenDialog(Dialog::NewServer))).push(mk(JOIN, p.ink2, false, Msg::OpenDialog(Dialog::JoinServer)));
            head = head.push(scrollable(tiles).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0)))).push(space().height(SPACE_2));
        }
        let mut rows = Column::new();
        match (self.sel_server, self.server()) {
            (Some(_), Some(s)) => {
                head = head.push(container(text(s.name.clone()).size(TEXT_MD).font(MEDIUM).color(p.ink)).padding([SPACE_1, SPACE_3]));
                let known = |k: Option<i64>| k.is_some_and(|k| s.categories.iter().any(|x| x.id == k));
                for ch in s.channels.iter().filter(|c| !known(c.category)) {
                    rows = rows.push(self.item(HASH, ch.name.clone(), self.current == Some(ch.id), ch.unread, false, Msg::Open(ch.id)));
                }
                for cat in s.categories.iter().rev() {
                    rows = rows.push(container(text(cat.name.to_uppercase()).size(TEXT_SM).color(p.ink3)).height(h).padding([0.0, SPACE_3]).align_y(iced::Center));
                    for ch in s.channels.iter().filter(|c| c.category == Some(cat.id)) {
                        rows = rows.push(self.item(HASH, ch.name.clone(), self.current == Some(ch.id), ch.unread, false, Msg::Open(ch.id)));
                    }
                }
                if s.role != Role::Member {
                    rows = rows.push(space().height(SPACE_2)).push(self.item(PLUS, "new channel".into(), false, 0, false, Msg::OpenDialog(Dialog::NewChannel(s.id)))).push(self.item(INVITE, "invite".into(), false, 0, false, Msg::NewInvite(s.id))).push(self.item(SETTINGS, "server settings".into(), false, 0, false, Msg::OpenSettings(s.id)));
                }
            }
            _ => {
                head = head.push(container(text("messages").size(TEXT_MD).font(MEDIUM).color(p.ink)).padding([SPACE_1, SPACE_3]));
                if let Some(st) = &self.state {
                    for d in &st.dms {
                        rows = rows.push(self.item_with(DM, d.name.clone(), self.current == Some(d.id), d.unread, d.unread > 0, Some(self.core.user_online(&d.name)), Msg::Open(d.id)));
                    }
                }
                rows = rows.push(space().height(SPACE_2)).push(self.item(PLUS, "new message".into(), false, 0, false, Msg::OpenDialog(Dialog::NewDm)));
            }
        }
        // The highlight sits behind the rows and moves by tweening its offset; rows have a fixed height so the offset is exact.
        let list: Element<Msg> = match self.hl_index() {
            // The rows are the base layer: a stack takes its size from its first child, so a highlight base would clip every row below it.
            Some(_) => stack![rows, column![space().height(self.hl.value()), container(space()).width(Fill).height(h).style(move |_| container::Style { background: flat(Color { a: 0.45, ..p.highlight }), border: Border { radius: r_row().into(), ..Default::default() }, ..Default::default() })]].into(),
            None => rows.into(),
        };
        let me = self.me();
        let foot = row![text(me.clone()).size(TEXT_SM).color(user_color(p, &me)).width(Fill).wrapping(text::Wrapping::None), self.conn_pill(), self.ibtn_at(LOGOUT, "sign out", Some(Msg::SignOut), tooltip::Position::Top)].align_y(iced::Center).padding([SPACE_2, SPACE_3]);
        let w: Length = if phone { Fill } else { self.panel_w().0.into() };
        container(column![scrollable(column![head, container(list).padding([0.0, SPACE_2])]).height(Fill), foot]).width(w).height(Fill).style(move |_| fill(p.surface)).into()
    }

    /// How tall a message row is expected to be. It only places the spacers that stand in for the rows the list does
    /// not draw, so a rough number is enough: an error moves the scrollbar a little, not the content.
    fn row_est(&self, m: &Message) -> f32 {
        // Measured from frames rather than guessed: a one-line text row is 32 px, and a row with a picture is 256 px
        // (the picture is capped at 260 high, and its label line and padding make up the rest).
        let mut h = 32.0;
        if !m.deleted {
            if let Some(a) = self.core.attachment(m.id) {
                h += if a.mime.starts_with("image/") { 224.0 } else { 40.0 };
            }
        }
        let lines = (m.content.chars().count() as f32 / 88.0).ceil().max(1.0);
        h + (lines - 1.0) * 18.0
    }

    /// Where a message sits in the window, by the same row heights the band uses. The list draws only the rows near
    /// the viewport, so the row someone was reading is usually not in the tree after a page of older history
    /// arrives; this is what keeps their place across it.
    fn est_offset_of(&self, id: i64) -> Option<f32> {
        let start = self.msgs.len().saturating_sub(self.window);
        let rows = &self.msgs[start..];
        let idx = rows.iter().position(|m| m.id == id)?;
        let mut y = 0.0f32;
        let mut prev_day: Option<i64> = None;
        for (i, m) in rows.iter().enumerate() {
            let day = local(m.created).div_euclid(86_400_000);
            let mut h = self.row_est(m);
            if prev_day != Some(day) {
                h += 26.0;
            }
            if self.unread_from == Some(m.id) {
                h += 28.0;
            }
            if i == idx {
                break;
            }
            y += h;
            prev_day = Some(day);
        }
        Some(y)
    }

    /// The rows worth drawing: a band around the viewport, plus the height of everything above and below it. The
    /// buffer either side is what keeps a fast scroll from showing blank space before the next frame lands.
    fn visible_band(&self, rows: &[Message]) -> (usize, usize, f32, f32) {
        const BUF: f32 = 320.0;
        let mut heights: Vec<f32> = Vec::with_capacity(rows.len());
        let mut prev_day: Option<i64> = None;
        for m in rows {
            let day = local(m.created).div_euclid(86_400_000);
            let mut h = self.row_est(m);
            if prev_day != Some(day) {
                h += 26.0;
            }
            if self.unread_from == Some(m.id) {
                h += 28.0;
            }
            heights.push(h);
            prev_day = Some(day);
        }
        let total: f32 = heights.iter().sum();
        let vh = if self.viewport_h.get() > 1.0 { self.viewport_h.get() } else { 640.0 };
        // While the list is following the newest message the scrollable is anchored at the bottom and reports no
        // scroll of its own, so the offset reads 0 while the view sits at the end. Reading that as the top would draw
        // the oldest rows into a viewport looking at the newest and leave a spacer where the messages should be.
        let top = if self.anchor { (total - vh).max(0.0) } else { self.scroll_off.max(0.0) };
        let lo = (top - BUF).max(0.0);
        let hi = (top + vh + BUF).min(total.max(1.0));
        let mut acc = 0.0f32;
        let mut i0 = rows.len();
        let mut i1 = rows.len();
        for (i, h) in heights.iter().enumerate() {
            if i0 == rows.len() && acc + *h > lo {
                i0 = i;
            }
            if acc >= hi {
                i1 = i;
                break;
            }
            acc += *h;
        }
        let pad_top: f32 = heights[..i0].iter().sum();
        let pad_bottom: f32 = heights[i1..].iter().sum();
        (i0, i1, pad_top, pad_bottom)
    }

    fn message_row<'a>(&'a self, m: &'a Message) -> Element<'a, Msg> {
        let p = self.pal();
        let me = self.me();
        let mine = m.author == me;
        let mention = !mine && koko_client_core::mentions(&m.content, &me);
        let phone = self.touch();
        let ucol = user_color(p, &m.author);
        let body_text: Element<Msg> = if m.deleted {
            text("message deleted").size(TEXT_BASE).color(p.ink3).into()
        } else {
            let mut t = row![self.message_body(&m.content, &m.author)];
            if let Some(code) = invite_code(&m.content).filter(|_| !mine) {
                t = t.push(button(text("join server").size(TEXT_SM).color(p.on_accent)).on_press(Msg::JoinCode(code)).padding([4.0, 10.0]).style(move |_, st| btn_style(p, false, true, r_sm(), st)));
            }
            if m.edited.is_some() {
                t = t.push(container(text("edited").size(TEXT_XS).color(p.ink2)).padding([0.0, 6.0]).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: 8.0.into(), ..Default::default() }, ..Default::default() }));
            }
            t.spacing(SPACE_2).align_y(iced::Center).width(Fill).into()
        };
        let gutter_time = text(hhmm(m.created)).size(TEXT_XS).color(p.ink3);
        let gutter_user: Element<Msg> = container(text(m.author.clone()).size(TEXT_BASE).font(MEDIUM).color(ucol).wrapping(text::Wrapping::None)).clip(true).align_x(iced::alignment::Horizontal::Right).width(Fill).into();
        let line: Element<Msg> = if phone {
            let mut c = Column::new().spacing(0);
            c = c.push(row![text(m.author.clone()).size(TEXT_BASE).font(MEDIUM).color(ucol), gutter_time].spacing(SPACE_2).align_y(iced::Center));
            c.push(body_text).into()
        } else {
            row![container(gutter_time).width(TIME_W), container(gutter_user).width(self.who_w()), body_text].spacing(SPACE_2).align_y(iced::Top).into()
        };
        // Chips above the row live outside the row's own button: a button nested inside a button loses the press to
        // the outer one, which is why pressing a reply chip selected the message underneath it.
        let mut above = Column::new().spacing(2);
        let mut has_above = false;
        let mut body = Column::new().spacing(2);
        if !m.deleted {
            if let Some(a) = self.core.attachment(m.id) {
                let pad = iced::Padding { top: 2.0, right: 0.0, bottom: 2.0, left: if phone { 0.0 } else { self.gutter() } };
                body = body.push(container(self.attachment_block(&a)).padding(pad));
            }
        }
        // A reply whose parent is not loaded used to draw nothing at all: the chip was only built when the parent
        // happened to be in the list, so the context vanished silently and there was no way to reach it. It draws a
        // chip either way now, and pressing it jumps - which loads the page around the parent if it is old.
        if let Some(parent) = m.reply_to {
            if !self.msgs.iter().any(|x| x.id == parent) {
                let label = "in reply to an older message";
                let chip = button(text(label).size(TEXT_SM).color(p.ink2)).on_press(Msg::JumpTo(parent)).padding([8.0, 12.0]).style(move |_, st| button::Style {
                    background: Some(if matches!(st, button::Status::Hovered) { lighten(p.surface2, 0.6) } else { p.surface2 }.into()),
                    text_color: p.ink2,
                    border: iced::Border { radius: r_sm().into(), ..Default::default() },
                    ..Default::default()
                });
                above = above.push(container(chip).padding(iced::Padding { top: 4.0, right: 0.0, bottom: 2.0, left: if phone { 0.0 } else { self.gutter() } }));
                has_above = true;
            }
        }
        if let Some(r) = m.reply_to.and_then(|id| self.msgs.iter().find(|x| x.id == id)) {
            let one: String = r.content.lines().next().unwrap_or("").to_string();
            let snip: String = if one.chars().count() > 70 { format!("{}…", one.chars().take(70).collect::<String>()) } else { one };
            let ac = user_color(p, &r.author);
            let q = row![text(r.author.clone()).size(TEXT_SM).color(ac), text(snip).size(TEXT_SM).color(p.ink2)].spacing(SPACE_2).align_y(iced::Center).height(18);
            let chip = button(q).on_press(Msg::JumpTo(r.id)).padding([0.0, SPACE_2]).style(move |_, st| button::Style {
                background: Some(if matches!(st, button::Status::Hovered) { lighten(p.surface2, 0.6) } else { p.surface2 }.into()),
                text_color: p.ink,
                border: iced::Border { radius: r_sm().into(), ..Default::default() },
                ..Default::default()
            });
            above = above.push(container(chip).padding(iced::Padding { top: 4.0, right: 0.0, bottom: 2.0, left: if phone { 0.0 } else { self.gutter() } }));
        }
        if self.selected_msg == Some(m.id) && !m.deleted {
            // One compact row: the actions sit at the right end of the message line, not on a line of their own.
            let admin = self.server().map(|s| s.role != Role::Member).unwrap_or(false);
            let small = |glyph: &'static [u8], tip: &'static str, on: Msg| -> Element<'a, Msg> {
                let b = button(container(icon(glyph, 15.0, p.ink2)).center(Fill)).on_press(on).width(24).height(24).padding(0).style(move |_, st| btn_style(p, false, false, r_sm(), st));
                self.tip_at(b.into(), tip, tooltip::Position::Left)
            };
            let mut a = row![small(REPLY, "reply", Msg::Reply(m.id))].spacing(2).align_y(iced::Center);
            if mine {
                a = a.push(small(EDIT, "edit", Msg::Edit(m.id)));
            }
            if mine || admin {
                a = a.push(small(TRASH, "delete", Msg::Delete(m.id)));
            }
            if phone {
                body = body.push(line).push(a);
            } else {
                body = body.push(row![line, a].spacing(SPACE_2).align_y(iced::Center));
            }
        } else {
            body = body.push(line);
        }
        let sel = self.selected_msg == Some(m.id);
        let tint = if mention { Some(lighten(p.mention, 0.08)) } else if sel { Some(p.surface2) } else { None };
        let mk = |tint: Option<Color>, body: Element<'a, Msg>| -> Element<'a, Msg> {
            button(body)
                .on_press(Msg::Select(m.id))
                .width(Fill)
                .padding([2.0, SPACE_3])
                .style(move |_, s| {
                    let hover = matches!(s, button::Status::Hovered);
                    button::Style {
                        background: tint.or(if hover { Some(lighten(p.surface2, 0.6)) } else { None }).map(Background::Color),
                        text_color: p.ink,
                        border: Border { radius: r_row().into(), ..Default::default() },
                        ..Default::default()
                    }
                })
                .into()
        };
        // The chip sits outside both the row button and the row's right-click area: a widget nested inside either one
        // loses its press to the outer wrapper, which is why pressing a reply chip selected the message underneath.
        let row: Element<Msg> = if has_above {
            column![
                above,
                mouse_area(mk(tint, body.into())).on_right_press(Msg::MsgMenu(Some(m.id)))
            ]
            .into()
        } else {
            mouse_area(mk(tint, body.into())).on_right_press(Msg::MsgMenu(Some(m.id))).into()
        };
        container(row).id(msg_id(m.id)).into()
    }

    /// The bytes on a message: an image drawn inline, anything else a card that opens on a press. `file_path` starts
    /// the download the first time it is asked, so the first paint is a placeholder and the next event draws it.
    fn attachment_block(&self, a: &Attachment) -> Element<'_, Msg> {
        let p = self.pal();
        if a.mime.starts_with("image/") {
            return match self.core.file_path(a) {
                Some(path) => {
                    let tick = self.image_tick.get() + 1;
                    self.image_tick.set(tick);
                    let handle = {
                        let mut map = self.image_handles.borrow_mut();
                        if let Some(slot) = map.get_mut(&a.id) {
                            slot.2 = tick;
                            slot.0.clone()
                        } else {
                            // Decode here, once, and hand iced complete pixels. A handle that carries a path is
                            // filled in later by the runtime, and the rasteriser panics if it is asked to draw one
                            // before that lands ("Image should be allocated").
                            match std::fs::read(&path).ok().and_then(|b| image::load_from_memory(&b).ok()) {
                                Some(img) => {
                                    let rgba = img.to_rgba8();
                                    let (w, h) = (rgba.width(), rgba.height());
                                    let natural_h = COLUMN_W * h as f32 / w as f32;
                                    // Cover draws the image scaled until it covers the box, and on this renderer that
                                    // scaled rectangle is what the primitive draws - a 400x1200 picture in a 360x240 box
                                    // drew 360x1080 at y -345, clipped only by the message pane, over the caption and
                                    // every row below it (measured on a frame, 2027-01-01). The clip never came from the
                                    // container. So the crop is cut in the pixels: the centred band that belongs in the
                                    // box, handed to the widget at the box's own aspect. Then Cover has nothing to
                                    // overflow.
                                    let (pw, ph, pixels) = if natural_h > PICTURE_CAP {
                                        let shown = (w as f32 * PICTURE_CAP / COLUMN_W).round().max(1.0) as u32;
                                        let top = (h.saturating_sub(shown)) / 2;
                                        let band = image::imageops::crop_imm(&rgba, 0, top, w, shown).to_image();
                                        (band.width(), band.height(), band.into_raw())
                                    } else {
                                        (w, h, rgba.into_raw())
                                    };
                                    let bytes = pixels.len();
                                    let handle = iced::widget::image::Handle::from_rgba(pw, ph, pixels);
                                    map.insert(a.id, (handle.clone(), bytes, tick, natural_h.min(PICTURE_CAP), None));
                                    // Oldest draw goes first. The bytes are still on disk, so a message scrolled
                                    // back into view decodes again instead of staying resident forever.
                                    const CAP: usize = 64 * 1024 * 1024;
                                    let mut total: usize = map.values().map(|(_, b, _, _, _)| *b).sum();
                                    while total > CAP && map.len() > 1 {
                                        let oldest = map.iter().filter(|(id, _)| **id != a.id).min_by_key(|(_, (_, _, t, _, _))| *t).map(|(id, _)| *id);
                                        match oldest.and_then(|id| map.remove(&id)) {
                                            Some((_, freed, _, _, _)) => total -= freed,
                                            None => break,
                                        }
                                    }
                                    handle
                                }
                                None => return text(format!("cannot draw {}", a.name)).size(TEXT_SM).color(p.ink3).into(),
                            }
                        }
                    };
                    // Fill the column and crop at the centre, capped at 260: the rule all four clients share. The
                    // drawn height is the picture's own size at the column width, so a portrait photo fills the
                    // width and is cropped - Contain fitted it inside the box and drew it as a ribbon in a gap.
                    let (drawn_h, crop) = self.image_handles.borrow().get(&a.id).map(|slot| (slot.3, slot.4)).unwrap_or((PICTURE_CAP, None));
                    // The drawn height is the number this client's picture rule is about, so a frame log can state it
                    // instead of leaving it to be read off a screenshot.
                    if std::env::var_os("KOKO_FRAME_LOG").is_some() {
                        eprintln!("picture: id={} drawn_h={:.1} cap={:.1} column={:.1}", a.id, drawn_h, PICTURE_CAP, COLUMN_W);
                    }
                    container(
                        container(
                            match crop {
                                Some(region) => iced::widget::image(handle).crop(region),
                                None => iced::widget::image(handle),
                            }
                            .content_fit(iced::ContentFit::Cover)
                            .width(iced::Length::Fill)
                            .height(iced::Length::Fixed(drawn_h)),
                        )
                        .max_width(COLUMN_W)
                        .max_height(PICTURE_CAP),
                    )
                }
                .style(move |_| container::Style { border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() })
                .into(),
                None => container(text(format!("loading {}…", a.name)).size(TEXT_SM).color(p.ink3)).into(),
            };
        }
        let card = button(
            row![text(a.name.clone()).size(TEXT_SM).color(p.ink), text(human_bytes(a.size)).size(TEXT_XS).color(p.ink3)]
                .spacing(SPACE_2)
                .align_y(iced::Center),
        )
        .on_press(Msg::OpenFile(a.id))
        .padding([6.0, 10.0])
        .style(move |_, st| btn_style(p, false, false, r_sm(), st));
        card.into()
    }

    fn conn_pill(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let (g, tint, label) = if self.online { (WIFI, p.ok, None) } else { (WIFI_OFF, p.warn, Some("offline, sending later")) };
        // Icon only: the sidebar footer is narrow. The tooltip carries the words.
        let _ = label;
        let _ = g;
        let c = container(iced::widget::Space::new()).width(10).height(10).style(move |_| container::Style { background: flat(tint), border: Border { radius: 5.0.into(), ..Default::default() }, ..Default::default() });
        let c = container(c).padding(SPACE_2);
        self.tip_at(c.into(), if self.online { "online" } else { "offline, messages send when you are back" }, tooltip::Position::Top)
    }

    fn messages_pane(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let Some(ch) = self.current else {
            return container(icon(if self.sel_server.is_some() { HASH } else { DM }, 28.0, p.ink3)).center(Fill).style(move |_| fill(p.bg)).into();
        };
        let mut head = row![].spacing(SPACE_1).align_y(iced::Center).padding([SPACE_1, SPACE_3]);
        if phone {
            head = head.push(self.ibtn(BACK, "back", Some(Msg::Pane(Pane::Channels))));
        }
        if !phone {
            head = head.push(self.ibtn(MENU, if self.chan_open { "hide channels" } else { "show channels" }, Some(Msg::ToggleChannels)));
        }
        let name = if self.channel_exists(ch) { self.channel_name(ch) } else { "this channel is gone".to_string() };
        // The header has whatever is left after the two panels and its own buttons. A channel name at the server's
        // limit is wider than that, so it is cut to the width it has and the whole name goes on a tooltip.
        let head_avail = (self.width - self.chan_w.clamp(PANEL_MIN, PANEL_MAX) - self.mem_w.clamp(PANEL_MIN, PANEL_MAX) - 170.0).max(60.0);
        let (head_name, head_cut) = self.cut_to_width(&name, head_avail);
        let head_row: Element<Msg> = row![icon(if self.sel_server.is_some() { HASH } else { DM }, SIZE_ICON, p.ink2), text(head_name).size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center).width(Fill).into();
        let head_row: Element<Msg> = if head_cut { self.tip_at(head_row, name.clone(), tooltip::Position::Bottom) } else { head_row };
        head = head.push(head_row);
        head = head.push(self.ibtn(SEARCH, "search", Some(Msg::OpenDialog(Dialog::Search))));
        if self.sel_server.is_some() {
            head = head.push(self.ibtn(MEMBERS, "members", Some(if phone { Msg::Pane(Pane::Members) } else { Msg::ToggleMembers })));
        }
        let start = self.msgs.len().saturating_sub(self.window);
        let rows = &self.msgs[start..];
        // Draw only the rows near the viewport. Three hundred rows with pictures measured 583 MB, and about 88% of
        // that is the cost of drawing all of them: the renderer lays out and tessellates every row in the column on
        // every frame, so capping the decoded images could never touch the expensive half. The rows outside the band
        // become two spacers of their estimated height, which keeps the scrollbar and the "load older history"
        // trigger working against a content height that is still the whole window.
        let (i0, i1, pad_top, pad_bottom) = self.visible_band(rows);
        let mut list = Column::new().spacing(0).padding([0.0, SPACE_2]);
        let today = local(now_ms()).div_euclid(86_400_000);
        // Track the day from the row above the band, so a band that starts mid-day does not draw a second "today"
        // line for messages that already had one above it.
        let mut last_day: Option<i64> = if i0 > 0 { Some(local(rows[i0 - 1].created).div_euclid(86_400_000)) } else { None };
        if pad_top > 0.5 {
            list = list.push(container(iced::widget::Space::new()).width(Fill).height(pad_top));
        }
        for m in rows.iter().take(i1).skip(i0) {
            // A day line before the first message of each day, in the reader's own zone: without it a message from a
            // week ago and one from this morning read the same, and a message sent late at night in UTC belongs to a
            // different day than its timestamp says.
            let day = local(m.created).div_euclid(86_400_000);
            if last_day != Some(day) {
                let rule = container(iced::widget::Space::new()).width(Fill).height(1).style(move |_| container::Style { background: flat(p.ink3), ..Default::default() });
                list = list.push(container(row![text(day_label(day, today)).size(TEXT_XS).color(p.ink3), rule].spacing(SPACE_2).align_y(iced::Center)).padding([SPACE_2, SPACE_3 + if phone { 0.0 } else { self.gutter() }]));
                last_day = Some(day);
            }
            if self.unread_from == Some(m.id) {
                // A pill, not a rule. The day line directly above is a hairline with small text on it, so a second
                // hairline with small text on it read as the same kind of line - two different meanings in one shape,
                // and the one above wins because it is what the eye has just learned. The accent fill carries "new"
                // without a rule, and a filled pill cannot be mistaken for a date.
                let pill = container(text("new messages").size(TEXT_XS).color(p.on_accent)).padding([1.0, 8.0]).style(move |_| container::Style { background: flat(p.accent), border: Border { radius: 999.0.into(), ..Default::default() }, ..Default::default() });
                list = list.push(container(pill).padding([SPACE_2, SPACE_3 + if phone { 0.0 } else { self.gutter() }]));
            }
            list = list.push(self.message_row(m));
        }
        if pad_bottom > 0.5 {
            list = list.push(container(iced::widget::Space::new()).width(Fill).height(pad_bottom));
        }
        // A message waiting to go belongs at the end of the list, so it is only drawn when the end is drawn.
        for o in self.core.outbox(Some(ch)).into_iter().filter(|_| pad_bottom <= 0.5) {
            // A message written while the server was unreachable used to land here as bare text: no name, no time,
            // no state, so it read as a delivered message that had lost its header, and nothing said whether it had
            // gone anywhere. Name it, and say which of the two things is true - it is on its way, or it is waiting
            // for the connection - because "sending" over a dead socket is a lie the screen would be telling.
            let state = if self.online { "sending" } else { "not sent yet" };
            let head = row![text(self.me()).size(TEXT_BASE).font(MEDIUM).color(p.ink), text(state).size(TEXT_XS).color(if self.online { p.ink3 } else { p.warn })].spacing(SPACE_2).align_y(iced::Center);
            list = list.push(container(column![head, text(o.content).size(TEXT_BASE).color(p.ink2)].spacing(2.0)).padding([2.0, SPACE_3 + if phone { 0.0 } else { self.gutter() }]));
        }
        // Instrumentation for the memory work, off unless asked for: how many rows this frame built, how many decoded
        // handles are held and what they cost, and what the process actually has. A number you cannot attribute is
        // worse than no number.
        if std::env::var_os("KOKO_FRAME_LOG").is_some() {
            let now = Instant::now();
            if self.frame_log_at.get().map(|t: Instant| now.duration_since(t).as_secs() >= 1).unwrap_or(true) {
                self.frame_log_at.set(Some(now));
                let (n, bytes) = {
                    let m = self.image_handles.borrow();
                    (m.len(), m.values().map(|(_, b, _, _, _)| *b).sum::<usize>())
                };
                let rss = std::fs::read_to_string("/proc/self/status").ok()
                    .and_then(|t| t.lines().find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap_or("?").to_string()))
                    .unwrap_or_else(|| "?".into());
                let (b0, b1, _, _) = self.visible_band(&self.msgs[start..]);
                eprintln!("frame: rows={} of={} window={} handles={} handle_bytes={} rss_kb={} scroll={:.0} first={:?} last={:?} anchor={}", b1 - b0, self.msgs.len().min(self.window), self.window, n, bytes, rss, self.scroll_off, self.msgs.first().map(|m| m.id), self.msgs.last().map(|m| m.id), self.anchor);
            }
        }
        let vp = &self.viewport_h;
        let scroll = scrollable(list).id(MSG_LIST).on_scroll(move |v| {
            vp.set(v.bounds().height);
            let at_bottom = v.absolute_offset().y + v.bounds().height >= v.content_bounds().height - 8.0;
            Msg::Scrolled(v.absolute_offset().y, at_bottom)
        }).height(Fill);
        let scroll = if self.anchor { scroll.anchor_bottom() } else { scroll };
        let scroll: Element<'_, Msg> = scroll.into();
        let typing: Vec<&str> = self.typing.iter().filter(|(c, u, _)| *c == ch && *u != self.me()).map(|(_, u, _)| u.as_str()).collect();
        let hint = match typing.len() {
            0 => String::new(),
            1 => format!("{} is typing", typing[0]),
            _ => format!("{} are typing", typing.join(", ")),
        };
        let mut col = column![head, scroll];
        // The way back sits in its own strip between the list and the typing line, so it takes vertical space
        // instead of floating over a row: a control that covers the end of a message is the same fault as one that
        // gets pushed off a narrow screen, and bottom padding inside the list cannot fix it - the padding lives at
        // the end of the list, while the reader who needs the pill is scrolled up in the middle of it.
        if self.new_while_away > 0 {
            let label = if self.new_while_away == 1 { "1 new message".to_string() } else { format!("{} new messages", self.new_while_away) };
            let pill = button(row![text(label).size(TEXT_XS).color(p.on_accent), text("\u{2193}").size(TEXT_SM).color(p.on_accent)].spacing(6).align_y(iced::Center))
                .on_press(Msg::JumpNewest)
                .padding([5.0, 12.0])
                .style(move |_, st| button::Style {
                    background: flat(if matches!(st, button::Status::Hovered | button::Status::Pressed) { mix(p.accent, p.on_accent, 0.15) } else { p.accent }),
                    text_color: p.on_accent,
                    border: Border { radius: 999.0.into(), ..Default::default() },
                    ..Default::default()
                });
            col = col.push(container(pill).width(Fill).align_x(iced::alignment::Horizontal::Center).padding([SPACE_1, SPACE_3]));
        }
        col = col.push(container(text(hint).size(TEXT_XS).color(p.ink2)).padding([0.0, SPACE_4]).height(18));
        let strip = |glyph: &'static [u8], label: String| -> Element<'_, Msg> {
            container(row![icon(glyph, 16.0, p.ink2), text(label).size(TEXT_SM).color(p.ink2).width(Fill), self.ibtn(CLOSE, "cancel", Some(Msg::CancelCompose))].spacing(SPACE_2).align_y(iced::Center))
                .padding(iced::Padding { top: 0.0, right: SPACE_2, bottom: 0.0, left: SPACE_3 })
                .style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: iced::border::Radius { top_left: r_md(), top_right: r_md(), bottom_left: 0.0, bottom_right: 0.0 }, ..Default::default() }, ..Default::default() })
                .into()
        };
        let mut above = false;
        if let Some(r) = self.reply.and_then(|rid| self.msgs.iter().find(|m| m.id == rid)) {
            col = col.push(container(strip(REPLY, r.author.clone())).padding([0.0, SPACE_3]));
            above = true;
        }
        if self.editing.is_some() {
            col = col.push(container(strip(EDIT, "editing".into())).padding([0.0, SPACE_3]));
            above = true;
        }
        let radius = if above { iced::border::Radius { top_left: 0.0, top_right: 0.0, bottom_left: r_md(), bottom_right: r_md() } } else { r_md().into() };
        let send: Element<'_, Msg> = if self.editing.is_some() { self.ibtn_at(CHECK, "save", Some(Msg::Send), tooltip::Position::Top) } else if self.input.trim().is_empty() { space().into() } else { self.ibtn_at(SEND, "send", Some(Msg::Send), tooltip::Position::Top) };
        let gone = !self.channel_exists(ch);
        let comp: Element<'_, Msg> = if gone {
            let words = self.last_sent.get(&ch).cloned().or_else(|| self.drafts.get(&ch).cloned());
            let lines: Element<'_, Msg> = match words {
                Some(w) => text(format!("not sent: {w}")).size(TEXT_BASE).color(p.ink).into(),
                None => text("you cannot write here").size(TEXT_SM).color(p.ink3).into(),
            };
            container(lines)
                .padding([SPACE_2, SPACE_3])
                .style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: r_md().into(), width: 1.0, color: p.line }, ..Default::default() })
                .into()
        } else {
            container(row![text_input(&format!("message {name}"), &self.input).id("composer").on_input(Msg::Input).on_submit(Msg::Send).padding([7.0, 8.0]).size(TEXT_BASE).width(Fill).style(move |_, s| bare_field_style(p, s)), send].spacing(SPACE_1).align_y(iced::Center))
                .padding([2.0, SPACE_1])
                .style(move |_| container::Style { background: flat(p.surface), border: Border { radius, width: 1.0, color: p.line }, ..Default::default() })
                .into()
        };
        let cands = self.mention_candidates();
        if !cands.is_empty() {
            let mut list = Column::new().spacing(2);
            for n in cands {
                let shown = if n == "everyone" { "@everyone".to_string() } else { format!("@{n}") };
                let colr = if n == "everyone" { p.accent } else { user_color(p, &n) };
                list = list.push(button(text(shown).size(TEXT_BASE).color(colr)).on_press(Msg::PickMention(n)).width(Fill).padding([SPACE_1, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
            let pop = container(list).padding(SPACE_1).width(260).style(move |_| container::Style { background: flat(p.surface2), border: Border { radius: r_md().into(), width: 1.0, color: p.line }, ..Default::default() });
            col = col.push(container(pop).padding(iced::Padding { top: 0.0, right: SPACE_3, bottom: 0.0, left: SPACE_3 }));
        } else {
            // Same slot either way: widget state is positional, and a shifted composer would lose its focus.
            col = col.push(space().height(0));
        }
        container(col.push(container(comp).padding(iced::Padding { top: SPACE_1, right: SPACE_3, bottom: SPACE_3, left: SPACE_3 })).width(Fill).height(Fill)).style(move |_| fill(p.bg)).into()
    }

    fn members_pane(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let phone = self.touch();
        let mut c = Column::new().spacing(0).padding(SPACE_2);
        let mut head = row![].align_y(iced::Center).spacing(SPACE_2);
        if phone {
            head = head.push(self.ibtn(BACK, "back", Some(Msg::Pane(Pane::Messages))));
        }
        if let Some(s) = self.server() {
            head = head.push(row![icon(MEMBERS, SIZE_ICON, p.ink2), text(s.members.len().to_string()).size(TEXT_SM).color(p.ink2)].spacing(SPACE_2).align_y(iced::Center));
            c = c.push(container(head).padding([SPACE_1, SPACE_2]));
            let me = self.me();
            for (name, role) in &s.members {
                let col = user_color(p, name);
                let here = *name == me && self.online || self.core.user_online(name);
                let member_avail = self.mem_w.clamp(PANEL_MIN, PANEL_MAX) - (SIZE_ICON + SPACE_2 * 2.0 + SPACE_3 * 2.0);
                let (shown, cut) = self.cut_to_width(name, member_avail);
                let mut r = row![self.presence_dot(here), text(shown).size(TEXT_BASE).color(col).width(Fill).wrapping(text::Wrapping::None)].height(Fill).align_y(iced::Center).spacing(SPACE_2);
                if *role != Role::Member {
                    r = r.push(icon(SHIELD, 16.0, p.ink2));
                }
                let can = *role != Role::Owner && *name != me && (s.role == Role::Owner || (s.role == Role::Admin && *role == Role::Member));
                let b: Element<Msg> = button(r).on_press(Msg::MemberMenu(Some(name.clone()))).width(Fill).height(self.row_h()).padding([0.0, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_row(), st)).into();
                let _ = can;
                // The whole name is on the row when it did not fit, so a member with a 32-character name is not
                // reduced to a prefix nobody can resolve.
                let b: Element<Msg> = if cut { self.tip_at(b, name, tooltip::Position::Left) } else { b };
                c = c.push(mouse_area(b).on_right_press(Msg::MemberMenu(Some(name.clone()))));
            }
        }
        let w: Length = if phone { Fill } else { self.panel_w().1.into() };
        container(scrollable(c)).width(w).height(Fill).style(move |_| fill(p.surface)).into()
    }

    /// Popup beside the category tag: every category and "no category", one click to pick. No dimming.
    fn view_category_menu(&self, cid: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(s) = self.server_of_channel(cid) else { return space().into() };
        let cur = s.channels.iter().find(|c| c.id == cid).and_then(|c| c.category);
        let entry = move |label: String, on: bool, pick: Option<i64>| -> Element<'static, Msg> {
            let tint = if on { p.accent } else { p.ink };
            let mark: Element<'static, Msg> = if on { icon(CHECK, SIZE_ICON, tint).into() } else { space().width(SIZE_ICON).into() };
            button(container(row![text(label).size(TEXT_SM).color(tint).width(Fill), mark].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(Msg::SetCategory(cid, pick)).width(Fill).height(CMENU_ROW).padding([0.0, SPACE_2]).style(move |_, st| btn_style(p, false, false, r_row(), st)).into()
        };
        let known = |k: Option<i64>| k.is_some_and(|k| s.categories.iter().any(|x| x.id == k));
        let mut c = Column::new().spacing(0).padding(SPACE_1).push(entry("no category".into(), !known(cur), None));
        for k in s.categories.iter().rev() {
            c = c.push(entry(k.name.clone(), cur == Some(k.id), Some(k.id)));
        }
        let card = container(c).width(160).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: r_md().into(), width: 1.0, color: p.line },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        let at = self.menu_at;
        let mh = 2.0 * SPACE_1 + CMENU_ROW * (s.categories.len() as f32 + 1.0);
        let x = at.x.min(self.width - 160.0 - SPACE_2).max(SPACE_2);
        let y = if at.y + mh + SPACE_2 > self.height { (at.y - mh).max(SPACE_2) } else { at.y };
        let place = container(mouse_area(card).on_press(Msg::Keep)).padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        mouse_area(container(place).width(Fill).height(Fill)).on_press(Msg::CategoryMenu(None)).on_right_press(Msg::CategoryMenu(None)).into()
    }

    /// Right-click menu for one message: reply, edit (own), copy text, delete (own, or admin).
    fn view_msg_menu(&self, id: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(m) = self.msgs.iter().find(|m| m.id == id) else { return space().into() };
        let mine = m.author == self.me();
        let admin = self.server().map(|s| s.role != Role::Member).unwrap_or(false);
        let h = if self.touch() { SIZE_TOUCH } else { CMENU_ROW };
        let entry = move |glyph: &'static [u8], label: &'static str, danger: bool, on: Msg| -> Element<'static, Msg> {
            let tint = if danger { p.danger } else { p.ink };
            button(container(row![icon(glyph, SIZE_ICON, tint), text(label).size(TEXT_SM).color(tint)].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(on).width(Fill).height(h).padding([0.0, SPACE_2]).style(move |_, st| {
                let mut b = btn_style(p, false, false, r_row(), st);
                b.text_color = tint;
                b
            }).into()
        };
        let mut c = Column::new().spacing(0).padding(SPACE_1);
        if !m.deleted {
            c = c.push(entry(REPLY, "reply", false, Msg::Reply(id)));
            if mine {
                c = c.push(entry(EDIT, "edit", false, Msg::Edit(id)));
            }
            c = c.push(entry(COPY, "copy text", false, Msg::CopyText(m.content.clone())));
            if mine || admin {
                c = c.push(entry(TRASH, "delete", true, Msg::Delete(id)));
            }
        } else {
            c = c.push(text("message deleted").size(TEXT_SM).color(p.ink3));
        }
        let card = container(c).width(180).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: r_md().into(), width: 1.0, color: p.line },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        // A popup beside the pointer, kept inside the window. The layer under it is invisible and only catches the outside click.
        let at = self.menu_at;
        let (mw, mh) = (180.0 + 2.0, 2.0 * SPACE_1 + CMENU_ROW * 4.0);
        let x = at.x.min(self.width - mw - SPACE_2).max(SPACE_2);
        let y = if at.y + mh + SPACE_2 > self.height { (at.y - mh).max(SPACE_2) } else { at.y };
        let place = container(mouse_area(card).on_press(Msg::Keep)).padding(iced::Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        mouse_area(container(place).width(Fill).height(Fill)).on_press(Msg::MsgMenu(None)).on_right_press(Msg::MsgMenu(None)).into()
    }

    /// Context menu on desktop and tablet, bottom sheet on phones. Moderation lives here, not inline in the list.
    fn view_member_menu(&self, name: &str) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(s) = self.server() else { return space().into() };
        let role = s.members.iter().find(|(n, _)| n == name).map(|(_, r)| r.clone()).unwrap_or(Role::Member);
        let me = self.me();
        let sid = s.id;
        let h = self.row_h().max(if self.touch() { SIZE_TOUCH } else { 36.0 });
        let entry = move |glyph: &'static [u8], label: &'static str, danger: bool, on: Msg| -> Element<'static, Msg> {
            let tint = if danger { p.danger } else { p.ink };
            button(container(row![icon(glyph, SIZE_ICON, tint), text(label).size(TEXT_SM).color(tint)].spacing(SPACE_2).align_y(iced::Center)).height(Fill).align_y(iced::Center)).on_press(on).width(Fill).height(h).padding([0.0, SPACE_2]).style(move |_, st| {
                let mut b = btn_style(p, false, false, r_row(), st);
                b.text_color = tint;
                b
            }).into()
        };
        let mut m = Column::new().spacing(0).padding(SPACE_1).push(container(text(name.to_string()).size(TEXT_MD).font(MEDIUM).color(user_color(p, name))).padding([SPACE_2, SPACE_3]));
        let fact = move |k: &'static str, v: String| -> Element<'static, Msg> { row![text(k).size(TEXT_SM).color(p.ink2).width(120), text(v).size(TEXT_SM).color(p.ink)].spacing(SPACE_2).into() };
        let mut facts = Column::new().spacing(SPACE_1).padding([0.0, SPACE_3]);
        match &self.member_info {
            Some(Ok(i)) => {
                // The card printed the status it read when it opened, while the member list beside it drew the live
                // one - two answers to the same question in one window. The live value wins; the snapshot is only
                // what the server said at the moment the card opened.
                let live = if i.username == me { self.online } else { self.core.user_online(&i.username) };
                facts = facts.push(fact("status", if live { "online".into() } else { "offline".into() })).push(fact("role", i.role.clone())).push(fact("joined server", ymd(i.joined))).push(fact("account created", ymd(i.account_created))).push(fact("messages here", i.messages.to_string()));
            }
            Some(Err(e)) => facts = facts.push(text(format!("could not load: {e}")).size(TEXT_SM).color(p.danger)),
            None => facts = facts.push(text("loading").size(TEXT_SM).color(p.ink3)),
        }
        m = m.push(facts).push(space().height(SPACE_1));
        m = m.push(entry(COPY, "copy username", false, Msg::CopyName(name.to_string())));
        if name != me {
            m = m.push(entry(DM, "message", false, Msg::MessageUser(name.to_string())));
        }
        if role != Role::Owner && name != me && s.role == Role::Owner {
            m = m.push(entry(SHIELD, if role == Role::Admin { "remove admin" } else { "make admin" }, false, Msg::Admin(sid, name.to_string(), role != Role::Admin)));
        }
        if role != Role::Owner && name != me && (s.role == Role::Owner || (s.role == Role::Admin && role == Role::Member)) {
            m = m.push(entry(KICK, "remove from server", true, Msg::Kick(sid, name.to_string())));
        }
        let card = container(m).width(if self.touch() { Length::Fill } else { Length::Fixed(300.0) }).style(move |_| container::Style {
            background: flat(p.surface2),
            border: Border { radius: (if self.touch() { iced::border::Radius { top_left: r_lg(), top_right: r_lg(), bottom_left: 0.0, bottom_right: 0.0 } } else { r_md().into() }), ..Default::default() },
            shadow: iced::Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..Default::default()
        });
        let place = if self.touch() { container(card).width(Fill).height(Fill).align_y(iced::alignment::Vertical::Bottom) } else { container(card).width(Fill).height(Fill).center(Fill) };
        mouse_area(container(place).width(Fill).height(Fill).style(move |_| fill(p.scrim))).on_press(Msg::MemberMenu(None)).into()
    }

    /// A click on empty space dismisses the open message action row. Buttons capture their own clicks first.
    fn view_main(&self) -> Element<'_, Msg> {
        let inner = self.view_main_inner();
        if self.selected_msg.is_some() { mouse_area(inner).on_press(Msg::ClearSelect).into() } else { inner }
    }

    fn view_main_inner(&self) -> Element<'_, Msg> {
        match self.layout() {
            Layout::Phone => match self.pane {
                Pane::Channels => self.channel_list(),
                Pane::Messages => self.messages_pane(),
                Pane::Members => self.members_pane(),
            },
            lay => {
                let p = self.pal();
                let (cw, mw) = self.panel_w();
                let mut r = row![self.rail()];
                if cw > 0.0 {
                    r = r.push(self.channel_list()).push(self.grip(Grip::Channels, p));
                }
                r = r.push(self.messages_pane());
                if lay == Layout::Desktop && mw > 0.0 {
                    r = r.push(self.grip(Grip::Members, p)).push(self.members_pane());
                }
                let ma = mouse_area(r);
                if self.drag.is_some() { ma.on_move(Msg::GripMove).on_release(Msg::GripUp).into() } else { ma.into() }
            }
        }
    }

    /// Drag handle between panels. Double-click collapses the panel.
    fn grip(&self, g: Grip, p: &'static Palette) -> Element<'_, Msg> {
        let live = self.drag == Some(g);
        let line = container(space().width(if live { 2.0 } else { 1.0 }).height(Fill)).style(move |_| fill(if live { p.accent } else { p.line }));
        mouse_area(container(line).width(GRIP_W).height(Fill).align_x(iced::Center).style(move |_| fill(p.surface)))
            .interaction(iced::mouse::Interaction::ResizingHorizontally)
            .on_press(Msg::GripDown(g))
            .on_double_click(Msg::GripCollapse(g))
            .into()
    }

    fn view_appearance(&self) -> Element<'_, Msg> {
        let p = self.pal();
        let seg = move |label: String, on: bool, m: Msg| -> Element<'_, Msg> {
            button(text(label).size(TEXT_SM).color(if on { p.on_accent } else { p.ink }))
                .on_press(m)
                .padding([6.0, 12.0])
                .style(move |_, s| {
                    let hover = matches!(s, button::Status::Hovered | button::Status::Pressed);
                    button::Style { background: flat(if on { p.accent } else if hover { p.highlight } else { p.surface2 }), text_color: p.ink, border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }
                })
                .into()
        };
        let field = |name: &'static str, body: Element<'static, Msg>| -> Element<'static, Msg> { column![text(name).size(TEXT_SM).font(MEDIUM).color(p.ink2), body].spacing(SPACE_2).into() };
        let themes = [(DTheme::Light, "light"), (DTheme::Dark, "dark"), (DTheme::Amoled, "amoled"), (DTheme::Contrast, "contrast")];
        let mut tr = Row::new().spacing(SPACE_2);
        for (t, n) in themes {
            tr = tr.push(seg(n.into(), self.ap.theme == t, Msg::SetTheme(t)));
        }
        let mut sr = Row::new().spacing(SPACE_2);
        for sh in Shape::ALL {
            sr = sr.push(seg(sh.name().into(), self.ap.shape == sh, Msg::SetShape(sh)));
        }
        let mut mr = Row::new().spacing(SPACE_2);
        mr = mr.push(seg("full".into(), !self.reduce_motion, Msg::SetReduceMotion(false)));
        mr = mr.push(seg("reduced".into(), self.reduce_motion, Msg::SetReduceMotion(true)));
        let onoff = |on: bool, msg: fn(bool) -> Msg| -> Element<'static, Msg> {
            row![seg("on".into(), on, msg(true)), seg("off".into(), !on, msg(false))].spacing(SPACE_2).into()
        };
        let swatch = move |c: Option<[u8; 3]>, label: &'static str| -> Element<'_, Msg> {
            let on = self.ap.accent == c;
            let col = c.map(|c| Color::from_rgb8(c[0], c[1], c[2])).unwrap_or(design::palette(self.ap.theme).accent);
            let b = button(space()).on_press(Msg::SetAccent(c)).width(28).height(28).padding(0).style(move |_, _| button::Style {
                background: flat(col),
                border: Border { radius: r_md().into(), width: if on { 2.0 } else { 0.0 }, color: p.ink },
                ..Default::default()
            });
            self.tip_at(b.into(), label, tooltip::Position::Top)
        };
        let mut ar = Row::new().spacing(SPACE_2).align_y(iced::Center).push(swatch(None, "theme default"));
        for (n, c) in PRESETS {
            ar = ar.push(swatch(Some(c), n));
        }
        let bad = !self.accent_in.is_empty() && parse_hex(&self.accent_in).is_none();
        let hexin = text_input("#rrggbb", &self.accent_in).on_input(Msg::AccentIn).width(110).padding(8).size(TEXT_SM).style(move |_, s| {
            let mut st = field_style(p, s);
            if bad {
                st.border = Border { radius: r_md().into(), width: 2.0, color: p.danger };
            }
            st
        });
        // A heading per group, with a thin rule above all but the first.
        let group = move |title: &'static str, rule: bool| -> Element<'_, Msg> {
            let mut c = Column::new().spacing(SPACE_3);
            if rule {
                c = c.push(container(space()).width(Fill).height(1).style(move |_| fill(p.line)));
            }
            c.push(text(title).size(TEXT_MD).font(MEDIUM).color(p.ink)).into()
        };
        let card = Column::new()
            .spacing(SPACE_4)
            .padding(SPACE_4)
            .width(420)
            .push(row![icon(SETTINGS, SIZE_ICON, p.ink2), text("settings").size(TEXT_MD).font(MEDIUM).color(p.ink), space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].spacing(SPACE_2).align_y(iced::Center))
            .push(group("Appearance", false))
            .push(field("Theme", tr.into()))
            .push(field("Accent color", column![ar, row![hexin, text(if bad { "use six hex digits" } else { "custom color" }).size(TEXT_XS).color(if bad { p.danger } else { p.ink3 })].spacing(SPACE_2).align_y(iced::Center)].spacing(SPACE_2).into()))
            .push(field("Button and panel shape", sr.into()))
            .push(field("Motion (this device only)", mr.into()))
            .push(text("Theme, accent and shape are saved on your account so your other devices follow, never messages. Motion stays on this device.").size(TEXT_XS).color(p.ink3));
        // The account write's result used to be dropped, so the sentence above had nothing standing behind it.
        let card = if self.ap_sync_failed {
            card.push(text("Could not save this on your account. It applies on this device; other devices will not follow.").size(TEXT_XS).color(p.danger))
        } else {
            card
        };
        let card = card
            .push(group("Notifications", true))
            .push(field("Notify me about new messages", onoff(self.notify, Msg::SetNotify)))
            .push(field("Hide the text and sender", onoff(self.hide_text, Msg::SetHideText)))
            .push(text("Notifications show the sender and the message by default, and only for channels you are not looking at. With hiding on they say \"New message\" and nothing else.").size(TEXT_XS).color(p.ink3))
            .push(group("System", true))
            .push(field("Start with the computer", onoff(self.autostart, Msg::SetAutostart)));
        let card = if update::current().is_none() {
            card
        } else {
            let (line, act): (String, Option<Element<'static, Msg>>) = match &self.upd {
                _ if !self.updates => ("Checking is off.".into(), None),
                Upd::Idle | Upd::Checking => ("Checking...".into(), None),
                Upd::Current => ("koko is up to date.".into(), None),
                Upd::Failed(e) => (format!("Could not check: {e}"), None),
                Upd::Downloading => ("Downloading...".into(), None),
                Upd::Staged(v) => (format!("{v} is downloaded and installs the next time koko starts."), None),
                Upd::Available(f) if f.file.is_some() => (format!("{} is available.", f.version), Some(button(text("download, install on next start").size(TEXT_BASE)).on_press(Msg::UpdateGet).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)).into())),
                Upd::Available(f) => (format!("{} is available. This install updates through its package manager or the download page.", f.version), Some(button(text("open the release page").size(TEXT_BASE)).on_press(Msg::Link(f.page.clone())).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)).into())),
            };
            let mut card = card.push(group("Updates", true)).push(field("Check for updates", onoff(self.updates, Msg::SetUpdates))).push(text(line).size(TEXT_BASE).color(p.ink));
            if let Some(a) = act {
                card = card.push(a);
            }
            card.push(text("Releases are not code-signed. koko checks each download against the SHA256SUMS published with the release before it installs anything. Checks run when koko starts and once a day.").size(TEXT_XS).color(p.ink3))
        };
        let card = container(scrollable(card)).max_height(660).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 16.0), blur_radius: 48.0 }, ..Default::default() });
        mouse_area(container(mouse_area(card).on_press(Msg::Keep)).center(Fill).style(move |_| fill(p.scrim))).on_press(Msg::DialogCancel).into()
    }

    /// The `@word` being typed at the end of the composer, without the `@`.
    fn mention_token(&self) -> Option<&str> {
        let w = self.input.rsplit(char::is_whitespace).next()?;
        let t = w.strip_prefix('@')?;
        t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')).then_some(t)
    }

    /// Names the @ popup offers: members of this server matching what is typed, and `everyone` for admins.
    fn mention_candidates(&self) -> Vec<String> {
        let Some(tok) = self.mention_token() else { return vec![] };
        let Some(s) = self.server() else { return vec![] };
        let tok = tok.to_lowercase();
        let mut out: Vec<String> = Vec::new();
        if s.role != Role::Member && "everyone".starts_with(&tok) {
            out.push("everyone".into());
        }
        out.extend(s.members.iter().map(|(n, _)| n.clone()).filter(|n| n.to_lowercase().starts_with(&tok)));
        out.truncate(6);
        // Typed in full already: nothing left to offer.
        if out.len() == 1 && out[0].to_lowercase() == tok {
            return vec![];
        }
        out
    }

    /// /kick name, /invite [name], /webhook name. Runs against the server the current channel belongs to.
    fn slash(&mut self, line: &str, ch: i64) -> Task<Msg> {
        let mut it = line.split_whitespace();
        let cmd = it.next().unwrap_or("");
        let arg = it.next().unwrap_or("").trim_start_matches('@').to_string();
        let Some((sid, sname)) = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.channels.iter().any(|c| c.id == ch))).map(|s| (s.id, s.name.clone())) else {
            self.notice = Some("slash commands work inside a server".into());
            return Task::none();
        };
        let core = self.core.clone();
        match cmd {
            "/kick" if arg.is_empty() => {
                self.notice = Some("usage: /kick username".into());
                Task::none()
            }
            "/kick" => Task::perform(async move { core.kick(sid, &arg).await.map(|_| format!("removed {arg} from {sname}")).map_err(err) }, Msg::Cmd),
            "/invite" => Task::perform(
                async move {
                    let code = core.create_invite(sid).await.map_err(err)?;
                    if arg.is_empty() {
                        return Ok(format!("invite code for {sname}: {code}"));
                    }
                    let dm = core.open_dm(&arg).await.map_err(err)?;
                    core.send(dm, &format!("Join {sname} with invite code {code}"), None).map_err(err)?;
                    Ok(format!("sent an invite to {arg}"))
                },
                Msg::Cmd,
            ),
            "/webhook" if arg.is_empty() => {
                self.notice = Some("usage: /webhook name".into());
                Task::none()
            }
            "/webhook" => Task::perform(async move { core.create_webhook(ch, &arg).await.map(|url| format!("webhook url, shown once: {url}")).map_err(err) }, Msg::Cmd),
            other => {
                self.notice = Some(format!("unknown command {other}, try /kick, /invite or /webhook"));
                Task::none()
            }
        }
    }

    fn complete_mention(&mut self, name: &str) {
        if let Some(i) = self.input.rfind('@') {
            self.input.truncate(i);
            self.input.push('@');
            self.input.push_str(name);
            self.input.push(' ');
        }
    }

    /// Message text with `@name` of a known member (or `@everyone` from an admin) drawn in the accent color. Names open the member card.
    /// The message as styled runs from koko-client-core's markdown. @mentions still turn into links in the plain parts.
    fn message_body<'a>(&'a self, content: &'a str, author: &str) -> Element<'a, Msg> {
        use koko_client_core::markdown::{self, BlockKind};
        let p = self.pal();
        let known: Vec<String> = self.server().map(|s| s.members.iter().map(|(n, _)| n.to_lowercase()).collect()).unwrap_or_default();
        let author_admin = self.server().map(|s| s.members.iter().any(|(n, r)| n == author && *r != Role::Member)).unwrap_or(false);
        let mut spans: Vec<iced::widget::text::Span<'a, String>> = Vec::new();
        let styled = |t: String, s: &markdown::Span, quote: bool| {
            let mut sp = iced::widget::span(t).color(if quote { p.ink2 } else { p.ink });
            if s.bold {
                sp = sp.font(MEDIUM);
            }
            if s.italic {
                sp = sp.font(Font { style: iced::font::Style::Italic, ..if s.bold { MEDIUM } else { FAMILY } }).color(p.ink2);
            }
            if s.strike {
                sp = sp.strikethrough(true);
            }
            if s.code {
                sp = sp.background(Background::Color(p.surface2)).padding(iced::Padding::from([0.0, 3.0]));
            }
            if s.spoiler {
                sp = sp.background(Background::Color(p.surface2)).color(p.ink3);
            }
            sp
        };
        for (n, block) in markdown::parse(content).into_iter().enumerate() {
            if n > 0 {
                spans.push(iced::widget::span("\n"));
            }
            let quote = block.kind == BlockKind::Quote;
            if quote {
                spans.push(iced::widget::span("\u{258e} ").color(p.ink3));
            }
            for s in &block.spans {
                if let Some(url) = &s.link {
                    spans.push(styled(s.text.clone(), s, false).color(p.accent).underline(true).link(url.clone()));
                    continue;
                }
                if s.code {
                    spans.push(styled(s.text.clone(), s, quote));
                    continue;
                }
                // @mentions in the plain parts.
                let mut plain = String::new();
                let chars: Vec<(usize, char)> = s.text.char_indices().collect();
                let mut i = 0;
                while i < chars.len() {
                    let (at, c) = chars[i];
                    let word_start = i == 0 || chars[i - 1].1.is_whitespace();
                    if c == '@' && word_start {
                        let mut j = i + 1;
                        while j < chars.len() && (chars[j].1.is_ascii_alphanumeric() || matches!(chars[j].1, '_' | '.' | '-')) {
                            j += 1;
                        }
                        let end = chars.get(j).map(|x| x.0).unwrap_or(s.text.len());
                        let name = &s.text[at + 1..end];
                        let lc = name.to_lowercase();
                        if !name.is_empty() && (known.contains(&lc) || (lc == "everyone" && author_admin)) {
                            if !plain.is_empty() {
                                spans.push(styled(std::mem::take(&mut plain), s, quote));
                            }
                            let mut sp = iced::widget::span(format!("@{name}")).color(p.accent);
                            if lc != "everyone" {
                                sp = sp.link(lc);
                            }
                            spans.push(sp);
                            i = j;
                            continue;
                        }
                    }
                    plain.push(c);
                    i += 1;
                }
                if !plain.is_empty() {
                    spans.push(styled(plain, s, quote));
                }
            }
        }
        // Break inside a word when there is no other place to break. The default is word wrapping, and a message
        // that is one long token - a URL, a hash, a word in a language that does not space its words - then runs
        // off the right edge and its ending is simply not on the screen. Seen on the v4.3.37 binary with a 95
        // character token: the row drew past the window edge.
        let t = iced::widget::rich_text(spans).size(TEXT_BASE).wrapping(iced::widget::text::Wrapping::WordOrGlyph).on_link_click(|n: String| Msg::Link(n));
        // Right-to-left messages sit against the right edge: the text shrinks to its content and a spacer takes the rest.
        if markdown::is_rtl(content) { row![space().width(Fill), t].width(Fill).into() } else { t.width(Fill).into() }
    }

    fn view_server_settings(&self, sid: i64) -> Element<'_, Msg> {
        let p = self.pal();
        let Some(s) = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == sid)) else { return space().into() };
        let field = |ph: &'static str, v: &str, f: fn(String) -> Msg| text_input(ph, v).on_input(f).on_submit(Msg::SaveSettings(sid)).padding(9).size(TEXT_BASE).style(move |_, st| field_style(p, st));
        let label = |t: &'static str| text(t).size(TEXT_SM).color(p.ink2);
        let icon_now = ServerIcon { letter: self.set_letter.clone(), font: self.set_font.into(), fg: self.set_fg.clone(), bg: self.set_bg.clone() };
        let preview = server_tile(&icon_now, 44.0, p);
        let mut fonts = row![].spacing(SPACE_1);
        for f in ICON_FONTS {
            let on = self.set_font == f;
            fonts = fonts.push(button(text(f).size(TEXT_SM).color(if on { p.on_accent } else { p.ink })).on_press(Msg::SetFont(f)).padding([5.0, 10.0]).style(move |_, st| btn_style(p, false, on, r_sm(), st)));
        }
        let mut cats = Column::new().spacing(2);
        for k in s.categories.iter().rev() {
            cats = cats.push(row![text(k.name.clone()).size(TEXT_BASE).color(p.ink).width(Fill), self.ibtn(EDIT, "rename", Some(Msg::OpenDialogPrefill(Dialog::RenameCategory(k.id), k.name.clone()))), self.ibtn(TRASH, "delete category (channels are kept)", Some(Msg::DeleteCategory(k.id)))].spacing(SPACE_2).align_y(iced::Center));
        }
        let mut chans = Column::new().spacing(2);
        for ch in &s.channels {
            let catname = ch.category.and_then(|k| s.categories.iter().find(|c| c.id == k)).map(|c| c.name.clone()).unwrap_or_else(|| "no category".into());
            chans = chans.push(row![icon(HASH, SIZE_ICON, p.ink3), text(ch.name.clone()).size(TEXT_BASE).color(p.ink).width(Fill), button(text(catname).size(TEXT_SM).color(p.ink2)).on_press(Msg::CategoryMenu(Some(ch.id))).padding([3.0, 8.0]).style(move |_, st| btn_style(p, false, false, r_sm(), st)), self.ibtn(EDIT, "rename", Some(Msg::OpenDialogPrefill(Dialog::RenameChannel(ch.id), ch.name.clone()))), self.ibtn(TRASH, "delete", Some(Msg::OpenDialog(Dialog::DeleteChannel(ch.id))))].spacing(SPACE_2).align_y(iced::Center));
        }
        let mut members = Column::new().spacing(2);
        for (name, role) in &s.members {
            let mut r = row![text(name.clone()).size(TEXT_BASE).color(user_color(p, name)).width(Fill), text(format!("{role:?}").to_lowercase()).size(TEXT_SM).color(p.ink3)].spacing(SPACE_2).align_y(iced::Center);
            if *role == Role::Member && s.role != Role::Member {
                r = r.push(self.ibtn(KICK, "remove from server", Some(Msg::Kick(sid, name.clone()))));
            }
            members = members.push(r);
        }
        let card = Column::new()
            .spacing(SPACE_3)
            .padding(SPACE_4)
            .width(Fill)
            .height(Fill)
            .push(row![icon(SETTINGS, SIZE_ICON, p.ink2), text("server settings").size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center))
            .push(label("name"))
            .push(field("server name", &self.set_name, Msg::SetName))
            .push(label("icon"))
            .push(row![preview, column![row![field("letter", &self.set_letter, Msg::SetLetter).width(60), field("#text", &self.set_fg, Msg::SetFg).width(100), field("#background", &self.set_bg, Msg::SetBg).width(120)].spacing(SPACE_1), fonts].spacing(SPACE_2)].spacing(SPACE_3).align_y(iced::Center))
            .push(row![label("categories"), space().width(Fill), self.ibtn(PLUS, "new category", Some(Msg::OpenDialog(Dialog::NewCategory(sid))))].align_y(iced::Center))
            .push(scrollable(cats).height(iced::Length::FillPortion(2)))
            .push(label("channels (click the grey tag to change category)"))
            .push(scrollable(chans).height(iced::Length::FillPortion(3)))
            .push(label("members"))
            .push(scrollable(members).height(iced::Length::FillPortion(3)))
            .push(row![
                button(row![icon(INVITE, SIZE_ICON, p.ink), text("invite link").size(TEXT_BASE)].spacing(SPACE_2)).on_press(Msg::NewInvite(sid)).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)),
                button(text("reset icon").size(TEXT_BASE)).on_press(Msg::ClearIcon(sid)).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st)),
                if s.role == Role::Owner {
                    button(text("delete server").size(TEXT_BASE).color(p.danger)).on_press(Msg::OpenDialog(Dialog::DeleteServer(sid))).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st))
                } else {
                    button(text("leave server").size(TEXT_BASE).color(p.danger)).on_press(Msg::OpenDialog(Dialog::LeaveServer(sid))).padding([8.0, 12.0]).style(move |_, st| btn_style(p, false, false, r_md(), st))
                },
                space().width(Fill),
                self.ibtn(CLOSE, "close", Some(Msg::DialogCancel)),
                self.pbtn(CHECK, "save", Some(Msg::SaveSettings(sid))),
            ].spacing(SPACE_2).align_y(iced::Center));
        let card = container(card).width(Fill).height(Fill).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, ..Default::default() });
        mouse_area(container(mouse_area(container(card).max_width(860).max_height(700)).on_press(Msg::Keep)).center(Fill).padding(SPACE_4).style(move |_| fill(p.scrim))).on_press(Msg::DialogCancel).into()
    }

    fn view_dialog<'a>(&'a self, d: &'a Dialog) -> Element<'a, Msg> {
        if *d == Dialog::Appearance {
            return self.view_appearance();
        }
        if let Dialog::ServerSettings(sid) = d {
            return self.view_server_settings(*sid);
        }
        let p = self.pal();
        let (title, hint, glyph): (&str, &str, &'static [u8]) = match d {
            Dialog::NewServer => ("create a server", "server name", PLUS),
            Dialog::JoinServer => ("join a server", "invite code", JOIN),
            Dialog::NewChannel(_) => ("new channel", "channel name", HASH),
            Dialog::ServerSettings(_) => ("server settings", "", SETTINGS),
            Dialog::RenameChannel(_) => ("rename channel", "channel name", EDIT),
            Dialog::DeleteChannel(_) => ("delete channel", "", TRASH),
            Dialog::LeaveServer(_) => ("leave server", "", KICK),
            Dialog::DeleteServer(_) => ("delete server", "type the server name", TRASH),
            Dialog::NewCategory(_) => ("new category", "category name", PLUS),
            Dialog::RenameCategory(_) => ("rename category", "category name", EDIT),
            Dialog::NewDm => ("new message", "username", AT),
            Dialog::Invite(_) => ("invite code", "", LINK),
            Dialog::Search => ("search", "search saved messages", SEARCH),
            Dialog::Appearance => ("settings", "", SETTINGS),
        };
        let mut card = Column::new().spacing(SPACE_3).padding(SPACE_4).width(380).push(row![icon(glyph, SIZE_ICON, p.ink2), text(title).size(TEXT_MD).font(MEDIUM).color(p.ink)].spacing(SPACE_2).align_y(iced::Center));
        match d {
            Dialog::DeleteChannel(cid) => {
                let name = self.state.as_ref().and_then(|st| st.servers.iter().flat_map(|s| s.channels.iter()).find(|c| c.id == *cid)).map(|c| c.name.clone()).unwrap_or_default();
                card = card.push(text(format!("delete #{name} and all its messages? This cannot be undone.")).size(TEXT_BASE).color(p.ink2));
            }
            Dialog::LeaveServer(sid) => {
                let name = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == *sid)).map(|s| s.name.clone()).unwrap_or_default();
                card = card.push(text(format!("leave {name}? You can rejoin with a new invite.")).size(TEXT_BASE).color(p.ink2));
            }
            Dialog::DeleteServer(sid) => {
                let name = self.state.as_ref().and_then(|st| st.servers.iter().find(|s| s.id == *sid)).map(|s| s.name.clone()).unwrap_or_default();
                card = card.push(text(format!("delete {name} with every channel and message, for everyone? This cannot be undone. Type its name to confirm.")).size(TEXT_BASE).color(p.ink2));
                card = card.push(text_input(hint, &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, st| field_style(p, st)));
            }
            Dialog::Invite(code) => {
                card = card.push(text(code.clone()).size(TEXT_XL).font(MEDIUM).color(p.accent)).push(text("anyone with this code can join").size(TEXT_SM).color(p.ink2));
            }
            _ => {
                card = card.push(text_input(hint, &self.dialog_text).id("dialog-input").on_input(Msg::DialogIn).on_submit(Msg::DialogOk).padding(11).size(TEXT_BASE).style(move |_, s| field_style(p, s)));
            }
        }
        if *d == Dialog::NewDm && !self.dm_hits.is_empty() {
            let me = self.me();
            let mut list = Column::new().spacing(2);
            for n in &self.dm_hits {
                let label = if *n == me { format!("{n} (you)") } else { n.clone() };
                list = list.push(button(text(label).size(TEXT_BASE).color(user_color(p, n))).on_press(Msg::PickDm(n.clone())).width(Fill).padding([SPACE_2, SPACE_3]).style(move |_, st| btn_style(p, false, false, r_sm(), st)));
            }
            card = card.push(list);
        }
        if *d == Dialog::Search {
            let mut res = Column::new().spacing(2);
            // An empty result list used to draw an empty box, which reads as "still searching" rather than "nothing
            // matched". Say it in words once there is a query to have failed on.
            let q = self.dialog_text.trim().to_string();
            if self.results.is_empty() && !q.is_empty() {
                res = res.push(container(text(format!("nothing matches \"{q}\"")).size(TEXT_SM).color(p.ink3)).padding([SPACE_2, 0.0]));
            }
            for m in &self.results {
                let snip: String = m.content.chars().take(90).collect();
                // Search covers every channel in the server, so a hit has to say which channel it came from.
                let ch = self.channel_name(m.channel_id);
                let dm = self.state.as_ref().is_some_and(|st| st.dms.iter().any(|c| c.id == m.channel_id));
                let ch = if dm || ch.starts_with('#') { ch } else { format!("#{ch}") };
                res = res.push(
                    row![
                        text(ch).size(TEXT_XS).color(p.ink3),
                        text(m.author.clone()).size(TEXT_SM).font(MEDIUM).color(user_color(p, &m.author)),
                        text(snip).size(TEXT_SM).color(p.ink)
                    ]
                    .spacing(SPACE_2),
                );
            }
            card = card.push(scrollable(res).height(200));
        }
        let mut btns = row![space().width(Fill), self.ibtn(CLOSE, "close", Some(Msg::DialogCancel))].spacing(SPACE_2).align_y(iced::Center);
        if !matches!(d, Dialog::Invite(_) | Dialog::Search) {
            btns = btns.push(self.pbtn(CHECK, "ok", Some(Msg::DialogOk)));
        }
        let card = container(card.push(btns)).style(move |_| container::Style { background: flat(p.surface), border: Border { radius: r_lg().into(), ..Default::default() }, shadow: iced::Shadow { color: Color { a: 0.35, ..Color::BLACK }, offset: iced::Vector::new(0.0, 16.0), blur_radius: 48.0 }, ..Default::default() });
        mouse_area(container(mouse_area(card).on_press(Msg::Keep)).center(Fill).style(move |_| fill(p.scrim))).on_press(Msg::DialogCancel).into()
    }
}


#[cfg(all(test, target_os = "linux"))]
mod display_tests {
    use super::missing_display;
    use std::ffi::OsStr;

    /// The three states, each asserted: both unset is the one that used to panic, and either one set is a display.
    #[test]
    fn a_display_is_required_and_either_variable_counts() {
        let x = OsStr::new(":0");
        let w = OsStr::new("wayland-0");
        assert!(missing_display(None, None), "neither variable set must count as no display");
        assert!(!missing_display(Some(x), None), "DISPLAY alone is a display");
        assert!(!missing_display(None, Some(w)), "WAYLAND_DISPLAY alone is a display");
        assert!(!missing_display(Some(x), Some(w)));
    }
}
#[cfg(test)]
mod panel_tests {
    use super::*;

    #[test]
    fn invite_codes_are_found_in_dm_text() {
        assert_eq!(invite_code("Join HQ with invite code a1b2c3d4e5f6"), Some("a1b2c3d4e5f6".into()));
        assert_eq!(invite_code("Join HQ with invite code nothex"), None);
        assert_eq!(invite_code("just chatting"), None);
    }

    #[test]
    fn dates() {
        // `civil` is pure UTC arithmetic and is tested as such, whatever zone the test machine is in.
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_785), (2026, 11, 28));
        assert_eq!(civil(11_016), (2000, 2, 29));
    }

    #[test]
    fn day_labels() {
        // Day numbers, so the test does not care what zone the machine is in.
        assert_eq!(day_label(20_785, 20_785), "today");
        assert_eq!(day_label(20_784, 20_785), "yesterday");
        assert_eq!(day_label(20_780, 20_785), "2026-11-23");
    }

    /// The reader's clock, and the case that makes it more than an hour of arithmetic: 23:30 UTC is already the next
    /// day in Casablanca. Skipped unless the test process is running in that zone:
    /// `TZ=Africa/Casablanca cargo test -p koko-ui`.
    #[test]
    fn a_late_message_is_the_next_day_locally() {
        if std::env::var("TZ").as_deref() != Ok("Africa/Casablanca") {
            eprintln!("skipped: run with TZ=Africa/Casablanca to check the reader's own clock");
            return;
        }
        assert_eq!(ymd(1_798_587_000_000), "2026-12-30", "23:30Z on the 29th is half past midnight on the 30th");
        assert_eq!(hhmm(1_798_587_000_000), "00:30");
        // Either side of Morocco's Ramadan change: +1 in February, +0 in March, same conversation.
        assert_eq!(hhmm(1_770_724_800_000), "13:00");
        assert_eq!(hhmm(1_772_366_400_000), "12:00");
    }

    #[test]
    fn panels_file_is_clamped_and_defaults() {
        let d = std::env::temp_dir().join(format!("koko-panels-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(load_panels(&d), (SIZE_LIST, SIZE_MEMBERS, true, true));
        std::fs::write(d.join("panels"), "9999 20 0 1\n").unwrap();
        assert_eq!(load_panels(&d), (PANEL_MAX, PANEL_MIN, false, true));
        let _ = std::fs::remove_dir_all(&d);
    }
}

fn icon_font(name: &str) -> Font {
    use iced::font::Family;
    Font { family: match name { "serif" => Family::Serif, "mono" => Family::Monospace, "cursive" => Family::Cursive, _ => Family::SansSerif }, weight: Weight::Medium, ..Font::DEFAULT }
}

fn hex_color(s: &str, fallback: Color) -> Color {
    parse_hex(s).map(|[r, g, b]| Color::from_rgb8(r, g, b)).unwrap_or(fallback)
}

/// A server's custom icon: its letter in the chosen font and colors on a rounded square.
fn server_tile<'a>(i: &ServerIcon, side: f32, p: &Palette) -> Element<'a, Msg> {
    let fg = hex_color(&i.fg, p.ink);
    let bg = hex_color(&i.bg, p.surface2);
    container(text(i.letter.clone()).size(side * 0.5).font(icon_font(&i.font)).color(fg)).center(Fill).width(side).height(side).style(move |_| container::Style { background: flat(bg), border: Border { radius: r_md().into(), ..Default::default() }, ..Default::default() }).into()
}
