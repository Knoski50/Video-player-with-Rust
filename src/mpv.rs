//! Small bindings for the libmpv client and OpenGL render APIs.
use libloading::Library;
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr::{self, NonNull},
    sync::Arc,
};

const FLAG: c_int = 3;
const DOUBLE: c_int = 5;
const NODE: c_int = 6;
const STRING: c_int = 1;
const INT64: c_int = 4;
const NODE_ARRAY: c_int = 7;
const NODE_MAP: c_int = 8;

type Handle = *mut c_void;
type Callback = Option<extern "C" fn(*mut c_void)>;

#[repr(C)]
pub(crate) struct RawEvent {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct EndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *const c_void,
}

#[repr(C)]
union NodeValue {
    number: f64,
    string: *const c_char,
    flag: c_int,
    integer: i64,
    list: *const NodeList,
}

#[repr(C)]
struct Node {
    value: NodeValue,
    format: c_int,
}

#[repr(C)]
struct NodeList {
    len: c_int,
    values: *const Node,
    keys: *const *const c_char,
}

#[repr(C)]
pub(crate) struct Param {
    kind: c_int,
    data: *mut c_void,
}

impl Param {
    pub(crate) fn new<T>(kind: c_int, value: &mut T) -> Self {
        Self {
            kind,
            data: ptr::from_mut(value).cast(),
        }
    }

    pub(crate) fn text(kind: c_int, value: &'static CStr) -> Self {
        Self {
            kind,
            data: value.as_ptr().cast_mut().cast(),
        }
    }

    pub(crate) const END: Self = Self {
        kind: 0,
        data: ptr::null_mut(),
    };
}

macro_rules! api {
    ($($field:ident: $ty:ty),* $(,)?) => {
        pub(crate) struct Api {
            $(pub(crate) $field: $ty,)*
            _library: Library,
        }

        impl Api {
            fn load(library: Library) -> Result<Self, String> {
                // The signatures mirror mpv/client.h and mpv/render.h. Retain the
                // library for at least as long as any copied function pointer.
                unsafe {
                    Ok(Self {
                        $($field: *library.get::<$ty>(
                            concat!("mpv_", stringify!($field), "\0").as_bytes()
                        ).map_err(|err| format!("libmpv symbol {}: {err}", stringify!($field)))?,)*
                        _library: library,
                    })
                }
            }
        }
    };
}

api! {
    client_api_version: unsafe extern "C" fn() -> std::ffi::c_ulong,
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    terminate_destroy: unsafe extern "C" fn(Handle),
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    observe_property: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *const RawEvent,
    set_wakeup_callback: unsafe extern "C" fn(Handle, Callback, *mut c_void),
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    render_context_create: unsafe extern "C" fn(*mut Handle, Handle, *mut Param) -> c_int,
    render_context_set_update_callback: unsafe extern "C" fn(Handle, Callback, *mut c_void),
    render_context_update: unsafe extern "C" fn(Handle) -> u64,
    render_context_render: unsafe extern "C" fn(Handle, *mut Param) -> c_int,
    render_context_free: unsafe extern "C" fn(Handle),
}

impl Api {
    pub(crate) fn check(&self, code: c_int) -> Result<(), String> {
        if code >= 0 {
            Ok(())
        } else {
            // libmpv returns a non-null static error string.
            Err(unsafe { CStr::from_ptr((self.error_string)(code)) }
                .to_string_lossy()
                .into_owned())
        }
    }
}

pub(crate) struct Wake(eframe::egui::Context);

impl Wake {
    pub(crate) fn new(context: &eframe::egui::Context) -> Box<Self> {
        Box::new(Self(context.clone()))
    }

    pub(crate) fn pointer(&mut self) -> *mut c_void {
        ptr::from_mut(self).cast()
    }
}

pub(crate) extern "C" fn wake(context: *mut c_void) {
    // Owners remove callbacks before dropping their boxed Wake.
    unsafe { &*context.cast::<Wake>() }.0.request_repaint();
}

#[derive(Debug)]
pub(crate) enum Event {
    Started,
    Loaded,
    End { eof: bool, error: Option<String> },
    Property(Property),
    Reply { id: u64, error: Option<String> },
    Overflow,
}

#[derive(Debug)]
pub(crate) enum Property {
    AtEnd(bool),
    Position(f64),
    Duration(f64),
    Paused(bool),
    Volume(f64),
    Muted(bool),
    Speed(f64),
    Subtitles(bool),
    Tracks(Vec<Track>),
    Decoder(String),
    Devices(Vec<Track>),
    Chapters(Vec<Track>),
}

#[derive(Debug, Default)]
pub(crate) struct Track {
    pub id: i64,
    pub kind: String,
    pub codec: String,
    pub width: i64,
    pub height: i64,
    pub rate: i64,
    pub time: f64,
    pub title: String,
    pub lang: String,
    pub selected: bool,
    pub external: bool,
    pub filename: String,
}

impl Track {
    pub fn label(&self) -> String {
        match (self.title.is_empty(), self.lang.is_empty()) {
            (false, false) => format!("{} ({})", self.title, self.lang),
            (false, true) => self.title.clone(),
            (true, false) => format!("Track {} ({})", self.id, self.lang),
            (true, true) => format!("Track {}", self.id),
        }
    }
}

pub(crate) struct Player {
    pub(crate) api: Arc<Api>,
    handle: NonNull<c_void>,
    _wake: Option<Box<Wake>>,
    next_reply: u64,
}

// libmpv's client API permits moving a handle across threads. Each Player
// has a single owner and drains its events on one thread at a time. The wake
// callback is installed after handoff. GL is separate.
unsafe impl Send for Player {}

impl Player {
    pub(crate) fn new() -> Result<Self, String> {
        #[cfg(windows)]
        let library = {
            use libloading::os::windows::{
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
                Library as WindowsLibrary,
            };
            let path = std::env::current_exe()
                .map_err(|err| err.to_string())?
                .with_file_name("libmpv-2.dll");
            // Use only the executable's directory and System32 for dependency lookup.
            unsafe {
                WindowsLibrary::load_with_flags(
                    &path,
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            }
            .map(Library::from)
            .map_err(|err| format!("Cannot load {}: {err}", path.display()))?
        };
        #[cfg(not(windows))]
        let library = unsafe { Library::new("libmpv.so.2") }
            .map_err(|err| format!("Cannot load libmpv.so.2: {err}"))?;
        let api = Arc::new(Api::load(library)?);
        // mpv's stable client API encodes the major version in the upper word.
        if unsafe { (api.client_api_version)() } >> 16 != 2 {
            return Err("libmpv client API 2 is required".into());
        }
        let player = Self {
            handle: NonNull::new(unsafe { (api.create)() })
                .ok_or("libmpv could not create a playback engine")?,
            api,
            _wake: None,
            next_reply: 1,
        };

        for (key, value) in [
            (c"config", c"no"),
            (c"load-scripts", c"no"),
            (c"ytdl", c"no"),
            (c"osc", c"no"),
            (c"terminal", c"no"),
            (c"input-default-bindings", c"no"),
            (c"idle", c"yes"),
            (c"vo", c"libmpv"),
            (c"profile", c"fast"),
            (c"hwdec", c"auto-safe"),
            (c"volume-max", c"200"),
            (c"sub-auto", c"exact"),
            (c"access-references", c"no"),
            (c"load-unsafe-playlists", c"no"),
            (c"demuxer-lavf-o", c"protocol_whitelist=[file,crypto,data]"),
            (c"screenshot-format", c"png"),
        ] {
            let result = unsafe {
                (player.api.set_option_string)(player.raw(), key.as_ptr(), value.as_ptr())
            };
            player
                .api
                .check(result)
                .map_err(|err| format!("libmpv option {}: {err}", key.to_string_lossy()))?;
        }
        if std::env::var_os("ALARA_MPV_LOG")
            .or_else(|| std::env::var_os("STILL_MPV_LOG"))
            .is_some()
        {
            for (key, value) in [(c"terminal", c"yes"), (c"msg-level", c"all=v")] {
                player.api.check(unsafe {
                    (player.api.set_option_string)(player.raw(), key.as_ptr(), value.as_ptr())
                })?;
            }
        }
        player
            .api
            .check(unsafe { (player.api.initialize)(player.raw()) })?;
        for (index, (name, format)) in [
            (c"time-pos", DOUBLE),
            (c"duration", DOUBLE),
            (c"pause", FLAG),
            (c"volume", DOUBLE),
            (c"mute", FLAG),
            (c"speed", DOUBLE),
            (c"sub-visibility", FLAG),
            (c"track-list", NODE),
            (c"hwdec-current", STRING),
            (c"audio-device-list", NODE),
            (c"chapter-list", NODE),
            (c"eof-reached", FLAG),
        ]
        .into_iter()
        .enumerate()
        {
            let result = unsafe {
                (player.api.observe_property)(player.raw(), index as u64, name.as_ptr(), format)
            };
            player.api.check(result)?;
        }
        Ok(player)
    }

    pub(crate) fn attach(&mut self, context: &eframe::egui::Context) {
        let mut callback = Wake::new(context);
        // Register only after handoff. mpv queues events until the first drain.
        unsafe {
            (self.api.set_wakeup_callback)(self.raw(), Some(wake), callback.pointer());
        }
        self._wake = Some(callback);
    }

    pub(crate) fn raw(&self) -> Handle {
        self.handle.as_ptr()
    }

    pub(crate) fn command(&mut self, args: &[&str]) -> Result<u64, String> {
        let strings = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "The command contains a NUL character".to_string())?;
        let argv = strings
            .iter()
            .map(|s| s.as_ptr())
            .chain([ptr::null()])
            .collect::<Vec<_>>();
        let id = self.next_reply;
        self.next_reply += 1;
        // libmpv copies the null-terminated argument list before returning.
        self.api
            .check(unsafe { (self.api.command_async)(self.raw(), id, argv.as_ptr()) })?;
        Ok(id)
    }

    pub(crate) fn load(&mut self, path: &Path, position: f64) -> Result<u64, String> {
        let path = path
            .to_str()
            .ok_or("This file path cannot be represented as UTF-8")?;
        // Escape file-local options with mpv's fixed-length quoting where needed.
        // Only a numeric start offset is supplied here. The path is its own argument.
        self.command(&[
            "loadfile",
            path,
            "replace",
            "-1",
            &format!("start={position:.3}"),
        ])
    }

    pub(crate) fn event(&mut self) -> Option<Event> {
        loop {
            // The returned structures remain valid until the next wait_event call.
            let event = unsafe { &*(self.api.wait_event)(self.raw(), 0.0) };
            match event.id {
                0 => return None,
                5 => {
                    return Some(Event::Reply {
                        id: event.userdata,
                        error: self.api.check(event.error).err(),
                    });
                }
                6 => return Some(Event::Started),
                7 => {
                    let end = unsafe { &*event.data.cast::<EndFile>() };
                    return Some(Event::End {
                        eof: end.reason == 0,
                        error: self.api.check(end.error).err(),
                    });
                }
                8 => return Some(Event::Loaded),
                22 => {
                    let property = unsafe { &*event.data.cast::<EventProperty>() };
                    if let Some(value) = read_property(event.userdata, property) {
                        return Some(Event::Property(value));
                    }
                }
                24 => return Some(Event::Overflow),
                _ => {}
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            (self.api.set_wakeup_callback)(self.raw(), None, ptr::null_mut());
            (self.api.terminate_destroy)(self.raw());
        }
    }
}

fn read_property(index: u64, property: &EventProperty) -> Option<Property> {
    // Validate the tagged data before accessing its C representation. Unavailable
    // media fields arrive as MPV_FORMAT_NONE with a null data pointer.
    let data = property.data;
    match (index, property.format) {
        (0, DOUBLE) => Some(Property::Position(unsafe { *data.cast::<f64>() })),
        (1, DOUBLE) => Some(Property::Duration(unsafe { *data.cast::<f64>() })),
        (2, FLAG) => Some(Property::Paused(unsafe { *data.cast::<c_int>() } != 0)),
        (3, DOUBLE) => Some(Property::Volume(unsafe { *data.cast::<f64>() })),
        (4, FLAG) => Some(Property::Muted(unsafe { *data.cast::<c_int>() } != 0)),
        (5, DOUBLE) => Some(Property::Speed(unsafe { *data.cast::<f64>() })),
        (6, FLAG) => Some(Property::Subtitles(unsafe { *data.cast::<c_int>() } != 0)),
        (7, NODE) => Some(Property::Tracks(read_tracks(unsafe {
            &*data.cast::<Node>()
        }))),
        (7, 0) => Some(Property::Tracks(Vec::new())),
        (8, STRING) => Some(Property::Decoder(text(unsafe {
            *data.cast::<*const c_char>()
        }))),
        (9, NODE) => Some(Property::Devices(read_tracks(unsafe {
            &*data.cast::<Node>()
        }))),
        (10, NODE) => Some(Property::Chapters(read_tracks(unsafe {
            &*data.cast::<Node>()
        }))),
        (11, FLAG) => Some(Property::AtEnd(unsafe { *data.cast::<c_int>() } != 0)),
        (10, 0) => Some(Property::Chapters(Vec::new())),
        (8, 0) => Some(Property::Decoder(String::new())),
        _ => None,
    }
}

fn text(value: *const c_char) -> String {
    if value.is_null() {
        String::new()
    } else {
        // Strings are borrowed from libmpv until the next event read.
        unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned()
    }
}

fn read_tracks(node: &Node) -> Vec<Track> {
    if node.format != NODE_ARRAY {
        return Vec::new();
    }
    let list = unsafe { &*node.value.list };
    (0..list.len as usize)
        .filter_map(|index| {
            let node = unsafe { &*list.values.add(index) };
            if node.format != NODE_MAP {
                return None;
            }
            let map = unsafe { &*node.value.list };
            let mut track = Track::default();
            for field in 0..map.len as usize {
                let key = unsafe { CStr::from_ptr(*map.keys.add(field)) };
                let node = unsafe { &*map.values.add(field) };
                match (key.to_bytes(), node.format) {
                    (b"name", STRING) => track.kind = text(unsafe { node.value.string }),
                    (b"description", STRING) => track.title = text(unsafe { node.value.string }),
                    (b"codec", STRING) => track.codec = text(unsafe { node.value.string }),
                    (b"demux-w", INT64) => track.width = unsafe { node.value.integer },
                    (b"demux-h", INT64) => track.height = unsafe { node.value.integer },
                    (b"demux-samplerate", INT64) => track.rate = unsafe { node.value.integer },
                    (b"time", DOUBLE) => track.time = unsafe { node.value.number },
                    (b"id", INT64) => track.id = unsafe { node.value.integer },
                    (b"type", STRING) => track.kind = text(unsafe { node.value.string }),
                    (b"title", STRING) => track.title = text(unsafe { node.value.string }),
                    (b"lang", STRING) => track.lang = text(unsafe { node.value.string }),
                    (b"external", FLAG) => track.external = unsafe { node.value.flag } != 0,
                    (b"external-filename", STRING) => {
                        track.filename = text(unsafe { node.value.string })
                    }
                    (b"selected", FLAG) => track.selected = unsafe { node.value.flag } != 0,
                    _ => {}
                }
            }
            Some(track)
        })
        .collect()
}
