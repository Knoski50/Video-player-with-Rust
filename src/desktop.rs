// Windows shell integration. OS callbacks enqueue actions and wake egui.
// Only the UI thread accesses the player or owns the COM session.
use crate::{app::App, hotkeys::Action};
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
};
use windows::{
    Foundation::{EventRegistrationToken, TimeSpan, TypedEventHandler},
    Media::*,
    Win32::{
        Foundation::*,
        System::{Com::*, DataExchange::COPYDATASTRUCT, Power::*, WinRT::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Result, factory, w},
};

use windows::Storage::Streams::{
    DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
};
enum Event {
    Seek(f64),
    Art(PathBuf, RandomAccessStreamReference),
    Button(u32),
    Media(SystemMediaTransportControlsButton),
    Rebuild,
    Open(crate::explorer::Open),
}
#[derive(Clone)]
struct Wake(Sender<Event>, egui::Context);
impl Wake {
    fn send(&self, e: Event) {
        if self.0.send(e).is_ok() {
            self.1.request_repaint();
        }
    }
}
struct Hook {
    wake: Wake,
    created: u32,
}
const KEY: windows::core::PCWSTR = w!("Alara.Queue.v1");

// WM_COPYDATA is synchronous. Copy only bounded UTF-8 paths, never commands.
unsafe extern "system" fn proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        let hook = &*(data as *const Hook);
        if msg == hook.created && msg != 0 {
            hook.wake.send(Event::Rebuild);
        }
        if msg == WM_COMMAND && wp.0 >> 16 == THBN_CLICKED as usize {
            hook.wake.send(Event::Button(wp.0 as u32 & 65535));
            return LRESULT(0);
        }
        if msg == WM_COPYDATA && lp.0 != 0 {
            let copy = &*(lp.0 as *const COPYDATASTRUCT);
            if !copy.lpData.is_null()
                && (1..=crate::explorer::LIMIT).contains(&(copy.cbData as usize))
            {
                let bytes =
                    std::slice::from_raw_parts(copy.lpData.cast::<u8>(), copy.cbData as usize);
                if let Some(request) = crate::explorer::Open::decode(copy.dwData, bytes) {
                    hook.wake.send(Event::Open(request));
                    return LRESULT(1);
                }
            }
            return LRESULT(0);
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}
pub fn forward_media() -> bool {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    forward_paths(&args)
}
fn forward_paths(args: &[PathBuf]) -> bool {
    if args.is_empty() {
        return false;
    }
    unsafe extern "system" fn find(hwnd: HWND, param: LPARAM) -> BOOL {
        unsafe {
            if !GetPropW(hwnd, KEY).is_invalid() && own_player(hwnd) {
                let found = &mut *(param.0 as *mut HWND);
                *found = hwnd;
                return BOOL(0);
            }
            BOOL(1)
        }
    }
    unsafe {
        let mut hwnd = HWND::default();
        let _ = EnumWindows(Some(find), LPARAM((&mut hwnd as *mut HWND) as isize));
        if hwnd.0.is_null() {
            return false;
        }
        let Some((tag, s)) = crate::explorer::Open::encode(args) else {
            return false;
        };
        let copy = COPYDATASTRUCT {
            dwData: tag,
            cbData: s.len() as u32,
            lpData: s.as_ptr() as _,
        };
        let mut result = 0;
        let _ = SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM((&copy as *const _) as isize),
            SMTO_ABORTIFHUNG,
            1500,
            Some(&mut result),
        );
        if result == 1 && tag == crate::explorer::PLAY {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        result == 1
    }
}

fn artwork(path: PathBuf, wake: Wake) {
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Ok(output) = std::process::Command::new(exe.with_file_name("ffmpeg.exe"))
            .creation_flags(0x08000000)
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file",
                "-threads",
                "1",
                "-filter_threads",
                "1",
                "-i",
            ])
            .arg(&path)
            .args([
                "-map",
                "0:v:0",
                "-frames:v",
                "1",
                "-vf",
                "scale=256:256:force_original_aspect_ratio=decrease",
                "-threads",
                "1",
                "-c:v",
                "png",
                "-f",
                "image2pipe",
                "pipe:1",
            ])
            .output()
        else {
            return;
        };
        if !output.status.success() || output.stdout.is_empty() {
            return;
        }
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return;
        }
        let _ = (|| -> Result<()> {
            let stream = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&stream)?;
            writer.WriteBytes(&output.stdout)?;
            writer.StoreAsync()?.get()?;
            writer.DetachStream()?;
            stream.Seek(0)?;
            wake.send(Event::Art(
                path,
                RandomAccessStreamReference::CreateFromStream(&stream)?,
            ));
            Ok(())
        })();
        unsafe {
            RoUninitialize();
        }
    });
}
struct Session(
    SystemMediaTransportControls,
    EventRegistrationToken,
    Option<EventRegistrationToken>,
);
impl Session {
    fn new(hwnd: HWND, wake: Wake) -> Result<Self> {
        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, _>()?;
        let c: SystemMediaTransportControls = unsafe { interop.GetForWindow(hwnd)? };
        c.SetIsPlayEnabled(true)?;
        c.SetIsPauseEnabled(true)?;
        c.SetIsStopEnabled(true)?;
        c.SetIsNextEnabled(true)?;
        c.SetIsPreviousEnabled(true)?;
        let seek_wake = wake.clone();
        let token = c.ButtonPressed(&TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            if let Some(args) = args {
                wake.send(Event::Media(args.Button()?));
            }
            Ok(())
        }))?;
        let seek = c
            .PlaybackPositionChangeRequested(&TypedEventHandler::<
                SystemMediaTransportControls,
                PlaybackPositionChangeRequestedEventArgs,
            >::new(move |_, args| {
                if let Some(args) = args {
                    seek_wake.send(Event::Seek(
                        args.RequestedPlaybackPosition()?.Duration as f64 / 10_000_000.,
                    ));
                }
                Ok(())
            }))
            .ok();
        Ok(Self(c, token, seek))
    }
    fn metadata(&self, title: &str, video: bool) -> Result<()> {
        let d = self.0.DisplayUpdater()?;
        d.ClearAll()?;
        let name = HSTRING::from(title);
        if video {
            d.SetType(MediaPlaybackType::Video)?;
            d.VideoProperties()?.SetTitle(&name)?;
        } else {
            d.SetType(MediaPlaybackType::Music)?;
            d.MusicProperties()?.SetTitle(&name)?;
        }
        d.Update()
    }
    fn timeline(&self, pos: u64, len: u64) -> Result<()> {
        let t = SystemMediaTransportControlsTimelineProperties::new()?;
        let ts = |sec: u64| TimeSpan {
            Duration: (sec as i64).saturating_mul(10_000_000),
        };
        t.SetStartTime(ts(0))?;
        t.SetMinSeekTime(ts(0))?;
        t.SetEndTime(ts(len))?;
        t.SetMaxSeekTime(ts(len))?;
        t.SetPosition(ts(pos.min(len)))?;
        self.0.UpdateTimelineProperties(&t)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(t) = self.2 {
            let _ = self.0.RemovePlaybackPositionChangeRequested(t);
        }
        let _ = self.0.RemoveButtonPressed(self.1);
        let _ = self.0.SetIsEnabled(false);
    }
}

fn buttons(task: &ITaskbarList3, hwnd: HWND, added: bool, playing: bool) -> bool {
    let mut buttons = [THUMBBUTTON::default(); 3];
    for (i, tip) in ["Previous", if playing { "Pause" } else { "Play" }, "Next"]
        .iter()
        .enumerate()
    {
        let mut bits = [0u8; 32];
        for y in 2..14 {
            for x in 2..14 {
                let h = 5 - (y as i32 - 7).abs();
                let on = match i {
                    0 => x == 2 || x >= 12 - 2 * h,
                    2 => x == 13 || x <= 3 + 2 * h,
                    _ if playing => matches!(x,4..=6|9..=11),
                    _ => x >= 4 && x <= 4 + 2 * h,
                };
                if on {
                    bits[y * 2 + x as usize / 8] |= 128 >> (x % 8);
                }
            }
        }
        let mask = bits.map(|b| !b);
        let icon = unsafe { CreateIcon(None, 16, 16, 1, 1, mask.as_ptr(), bits.as_ptr()) }
            .unwrap_or_default();
        let mut text = [0u16; 260];
        for (slot, ch) in text.iter_mut().zip(tip.encode_utf16()) {
            *slot = ch;
        }
        buttons[i] = THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP,
            iId: 101 + i as u32,
            hIcon: icon,
            szTip: text,
            ..Default::default()
        };
    }
    unsafe {
        let result = if added {
            task.ThumbBarUpdateButtons(hwnd, &buttons)
        } else {
            task.ThumbBarAddButtons(hwnd, &buttons)
        };
        for b in buttons {
            let _ = DestroyIcon(b.hIcon);
        }
        result.is_ok()
    }
}
pub struct Desktop {
    hwnd: HWND,
    hook: Box<Hook>,
    rx: Receiver<Event>,
    incoming: Vec<crate::explorer::Open>,
    task: Option<ITaskbarList3>,
    added: bool,
    session: Option<Session>,
    enabled: bool,
    awake: bool,
    last: Option<(bool, bool, u64, u64)>,
    title: Option<(PathBuf, bool, bool)>,
    initialized: bool,
}
impl Desktop {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let RawWindowHandle::Win32(handle) = cc.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        let hwnd = HWND(handle.hwnd.get() as _);
        let (tx, rx) = mpsc::channel();
        unsafe {
            let initialized = RoInitialize(RO_INIT_SINGLETHREADED).is_ok();
            // The boxed callback data stays at a fixed address until Drop removes the subclass.
            let hook = Box::new(Hook {
                wake: Wake(tx, cc.egui_ctx.clone()),
                created: RegisterWindowMessageW(w!("TaskbarButtonCreated")),
            });
            if SetWindowSubclass(hwnd, Some(proc), 1, (&*hook as *const Hook) as usize).as_bool() {
                let _ = SetPropW(hwnd, KEY, HANDLE(1usize as _));
            }
            let task: Option<ITaskbarList3> =
                CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok();
            if let Some(t) = &task {
                let _ = t.HrInit();
            }
            Self {
                hwnd,
                hook,
                rx,
                incoming: Vec::new(),
                task,
                added: false,
                session: None,
                enabled: false,
                awake: false,
                last: None,
                title: None,
                initialized,
            }
        }
    }
    pub fn sync(&mut self, a: &mut App, ctx: &egui::Context) {
        use SystemMediaTransportControlsButton as B;
        for event in self.rx.try_iter() {
            match event {
                Event::Art(path, art)
                    if a.settings.system_media
                        && !a.settings.hide_title
                        && a.ready()
                        && a.current.as_ref() == Some(&path) =>
                {
                    if let Some(s) = &self.session
                        && let Ok(d) = s.0.DisplayUpdater()
                    {
                        let _ = d.SetThumbnail(&art);
                        let _ = d.Update();
                    }
                }
                Event::Seek(seconds) if a.ready() && seconds >= 0. && seconds <= a.duration => {
                    a.command(&["seek", &seconds.to_string(), "absolute+exact"])
                }
                Event::Rebuild => {
                    self.last = None;
                    self.added = false;
                }
                Event::Open(request) => self.incoming.push(request),
                Event::Button(101) | Event::Media(B::Previous) => a.next(ctx, true, false),
                Event::Button(103) | Event::Media(B::Next) => a.next(ctx, false, false),
                Event::Button(102) => a.action(ctx, Action::Play),
                Event::Media(B::Play) if a.paused && a.ready() => a.action(ctx, Action::Play),
                Event::Media(B::Pause) => a.set_bool("pause", true),
                Event::Media(B::Stop) => a.stop(ctx),
                _ => {}
            }
        }
        // Finish any earlier startup file selection before appending to it.
        if !a.resolving_files() {
            let mut target = None;
            let count = a.playlist.len();
            for request in self.incoming.drain(..) {
                if let Some(path) = request.append(&mut a.playlist) {
                    target = Some(path);
                }
            }
            if let Some(path) = target {
                a.play(ctx, path);
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            } else if a.playlist.len() > count {
                a.notice(ctx, "Added to playlist".into());
            }
        }
        let ready = a.ready();
        let playing = ready && !a.paused;
        let awake = playing && a.settings.prevent_sleep && a.has_video();
        if awake != self.awake {
            unsafe {
                SetThreadExecutionState(if awake {
                    ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
                } else {
                    ES_CONTINUOUS
                });
            }
            self.awake = awake;
        }
        if self.enabled != a.settings.system_media {
            self.enabled = a.settings.system_media;
            self.session = None;
            self.title = None;
            self.last = None;
            if self.enabled {
                match Session::new(self.hwnd, self.hook.wake.clone()) {
                    Ok(s) => self.session = Some(s),
                    Err(_) => a.notice(ctx, "Windows media controls are unavailable.".into()),
                }
            }
        }
        if let Some(session) = &self.session {
            if ready && let Some(path) = &a.current {
                let hide = a.settings.hide_title;
                let video = a.has_video();
                if !self
                    .title
                    .as_ref()
                    .is_some_and(|(p, v, h)| p == path && *v == video && *h == hide)
                {
                    let name = if hide { "Alara".to_owned() } else { a.title() };
                    let _ = session.metadata(&name, video);
                    if !hide && path.is_absolute() && crate::files::local_path(path).is_ok() {
                        artwork(path.clone(), self.hook.wake.clone());
                    }
                    self.title = Some((path.clone(), video, hide));
                }
            } else {
                self.title = None;
            }
        }
        let state = (ready, playing, a.position as u64, a.duration.ceil() as u64);
        if self.last == Some(state) {
            return;
        }
        let changed = self.last.is_none_or(|s| (s.0, s.1) != (ready, playing));
        self.last = Some(state);
        if let Some(session) = &self.session {
            if changed {
                let _ = session.0.SetIsEnabled(ready);
                let _ = session.0.SetPlaybackStatus(if !ready {
                    MediaPlaybackStatus::Stopped
                } else if playing {
                    MediaPlaybackStatus::Playing
                } else {
                    MediaPlaybackStatus::Paused
                });
            }
            if ready && state.3 > 0 {
                let _ = session.0.SetPlaybackRate(a.settings.speed);
                let _ = session.timeline(state.2, state.3);
            }
        }
        if let Some(t) = &self.task {
            unsafe {
                if changed || !self.added {
                    self.added = buttons(t, self.hwnd, self.added, playing);
                }
                let _ = t.SetProgressState(
                    self.hwnd,
                    if !ready || state.3 == 0 {
                        TBPF_NOPROGRESS
                    } else if playing {
                        TBPF_NORMAL
                    } else {
                        TBPF_PAUSED
                    },
                );
                if ready && state.3 > 0 {
                    let _ = t.SetProgressValue(self.hwnd, state.2.min(state.3), state.3);
                }
            }
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe {
            let _ = RemovePropW(self.hwnd, KEY);
            let _ = RemoveWindowSubclass(self.hwnd, Some(proc), 1);
            if self.awake {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
            self.session = None;
            self.task = None;
            if self.initialized {
                RoUninitialize();
            }
        }
    }
}

fn own_player(hwnd: HWND) -> bool {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::Threading::*;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut buf = vec![0u16; 32768];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut n,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        ok && std::env::current_exe()
            .is_ok_and(|p| p == std::ffi::OsString::from_wide(&buf[..n as usize]))
    }
}

pub fn explorer(enable: bool) -> Result<()> {
    use windows::Win32::System::Registry::*;
    fn set(path: &str, name: &str, value: &str) -> Result<()> {
        let bytes: Vec<u8> = value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        unsafe {
            let mut key = HKEY::default();
            RegCreateKeyW(HKEY_CURRENT_USER, &HSTRING::from(path), &mut key).ok()?;
            let result = RegSetValueExW(key, &HSTRING::from(name), 0, REG_SZ, Some(&bytes));
            let _ = RegCloseKey(key);
            result.ok()
        }
    }
    let exe = std::env::current_exe()?.display().to_string();
    for kind in ["video", "audio"] {
        for (verb, label, args) in [
            ("Play", "Play with Alara", ""),
            ("Queue", "Add to Alara playlist", "--enqueue "),
        ] {
            let key = format!(r"Software\Classes\SystemFileAssociations\{kind}\shell\Alara.{verb}");
            let command = format!(r"{key}\command");
            let value = format!(r#""{exe}" {args}"%1""#);
            if enable {
                set(&key, "", label)?;
                set(&key, "Icon", &format!(r#""{exe}",0"#))?;
                set(&key, "MultiSelectModel", "Single")?;
                set(&command, "", &value)?;
            } else {
                let mut buf = vec![0u16; 32768];
                let mut len = (buf.len() * 2) as u32;
                unsafe {
                    if RegGetValueW(
                        HKEY_CURRENT_USER,
                        &HSTRING::from(command),
                        None,
                        RRF_RT_REG_SZ,
                        None,
                        Some(buf.as_mut_ptr().cast()),
                        Some(&mut len),
                    )
                    .is_ok()
                        && String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)])
                            == value
                    {
                        RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)).ok()?;
                    }
                }
            }
        }
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

#[test]
fn explorer_process_handoff() {
    use std::time::{Duration, Instant};
    const CHILD: &str = "ALARA_TEST_FORWARD_PATH";
    if let Some(path) = std::env::var_os(CHILD) {
        assert!(forward_paths(&[PathBuf::from(path)]));
        return;
    }
    let path = std::env::temp_dir().join(format!("Alara handoff {}.mkv", std::process::id()));
    let file = std::fs::File::create_new(&path).unwrap();
    let (tx, rx) = mpsc::channel();
    let hook = Box::new(Hook {
        wake: Wake(tx, egui::Context::default()),
        created: 0,
    });
    // A hidden top-level window exercises enumeration and the actual
    // subclass callback without a display driver or playback engine.
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("Alara test"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            HWND::default(),
            HMENU::default(),
            HINSTANCE::default(),
            None,
        )
        .unwrap();
        SetWindowSubclass(hwnd, Some(proc), 1, (&*hook as *const Hook) as usize)
            .ok()
            .unwrap();
        SetPropW(hwnd, KEY, HANDLE(1usize as _)).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "desktop::explorer_process_handoff"])
            .env(CHILD, &path)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let status = loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            if let Some(exit) = child.try_wait().unwrap() {
                break exit;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                break child.wait().unwrap();
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let _ = RemovePropW(hwnd, KEY);
        let _ = RemoveWindowSubclass(hwnd, Some(proc), 1);
        DestroyWindow(hwnd).unwrap();
        drop(file);
        std::fs::remove_file(&path).unwrap();
        assert!(status.success());
    }
    let Event::Open(open) = rx.try_recv().expect("expected a forwarded file") else {
        panic!("wrong event")
    };
    let old = PathBuf::from("existing.mp4");
    let mut queue = vec![old.clone()];
    assert_eq!(open.append(&mut queue), Some(path.clone()));
    assert_eq!(queue, [old, path]);
}
