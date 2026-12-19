//! Renders directly into GL storage shared with the egui painter.
use crate::mpv::{self, Api, Param, Player, Wake};
use eframe::{
    egui, egui_glow,
    glow::{self, HasContext},
};
use libloading::Library;
use std::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr::{self, NonNull},
    sync::{Arc, Mutex},
};

const API_TYPE: c_int = 1;
const OPENGL_INIT_PARAMS: c_int = 2;
const OPENGL_FBO: c_int = 3;
const FLIP_Y: c_int = 4;
const BLOCK_FOR_TARGET_TIME: c_int = 12;
const UPDATE_FRAME: u64 = 1;

type ResolverFn = unsafe extern "system" fn(*const c_char) -> *const c_void;

struct Resolver {
    gl: Library,
    native: Option<ResolverFn>,
    #[cfg(not(windows))]
    egl: Option<(Library, ResolverFn, unsafe extern "C" fn() -> *const c_void)>,
}

impl Resolver {
    fn new() -> Result<Box<Self>, String> {
        #[cfg(windows)]
        let (gl, symbol) = (
            unsafe {
                libloading::os::windows::Library::load_with_flags(
                    "opengl32.dll",
                    libloading::os::windows::LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            }
            .map(Library::from),
            b"wglGetProcAddress".as_slice(),
        );
        #[cfg(not(windows))]
        let (gl, symbol) = (
            unsafe { Library::new("libGL.so.1") },
            b"glXGetProcAddressARB".as_slice(),
        );
        let gl = gl.map_err(|err| format!("Cannot load OpenGL: {err}"))?;
        let native = unsafe { gl.get::<ResolverFn>(symbol).ok().map(|proc| *proc) };
        #[cfg(not(windows))]
        let egl = unsafe {
            Library::new("libEGL.so.1").ok().and_then(|lib| {
                let resolve = *lib.get(b"eglGetProcAddress").ok()?;
                let current = *lib.get(b"eglGetCurrentContext").ok()?;
                Some((lib, resolve, current))
            })
        };
        Ok(Box::new(Self {
            gl,
            native,
            #[cfg(not(windows))]
            egl,
        }))
    }

    extern "C" fn resolve(context: *mut c_void, name: *const c_char) -> *const c_void {
        // Called by libmpv while its GL context is current; both pointers are valid.
        let resolver = unsafe { &*context.cast::<Self>() };
        #[cfg(not(windows))]
        if let Some((_, resolve, current)) = &resolver.egl
            && !unsafe { current() }.is_null()
        {
            let address = unsafe { resolve(name) };
            if !address.is_null() {
                return address;
            }
        }
        if let Some(resolve) = resolver.native {
            let address = unsafe { resolve(name) };
            // wglGetProcAddress can return small sentinel values or -1.
            if (4..usize::MAX).contains(&(address as usize)) {
                return address;
            }
        }
        unsafe {
            resolver
                .gl
                .get::<unsafe extern "system" fn()>(CStr::from_ptr(name).to_bytes_with_nul())
                .map(|proc| *proc as *const c_void)
                .unwrap_or(ptr::null())
        }
    }
}

#[repr(C)]
struct GlInit {
    resolve: extern "C" fn(*mut c_void, *const c_char) -> *const c_void,
    context: *mut c_void,
}

#[repr(C)]
struct GlFramebuffer {
    fbo: c_int,
    width: c_int,
    height: c_int,
    internal_format: c_int,
}

struct Target {
    framebuffer: glow::Framebuffer,
    color: glow::Renderbuffer,
    size: (i32, i32),
}

impl Target {
    fn new(gl: &glow::Context, size: (i32, i32)) -> Result<Self, String> {
        // The current context belongs to eframe's single GL viewport thread.
        unsafe {
            let framebuffer = gl.create_framebuffer()?;
            let color = match gl.create_renderbuffer() {
                Ok(color) => color,
                Err(err) => {
                    gl.delete_framebuffer(framebuffer);
                    return Err(err);
                }
            };
            let target = Self {
                framebuffer,
                color,
                size,
            };
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(color));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, size.0, size.1);
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::RENDERBUFFER,
                Some(color),
            );
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                target.destroy(gl);
                return Err("OpenGL could not allocate a video framebuffer".into());
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Ok(target)
        }
    }

    fn destroy(self, gl: &glow::Context) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_renderbuffer(self.color);
        }
    }
}

struct Renderer {
    api: Arc<Api>,
    handle: NonNull<c_void>,
    _resolver: Box<Resolver>,
    _wake: Box<Wake>,
    target: Option<Target>,
    error: Option<String>,
}

// egui requires a Send + Sync paint closure. Renderer is private and all calls
// using its GL handle go through Video on the originating eframe GL thread.
// A callback dropped elsewhere can only release the shared Rust reference.
unsafe impl Send for Renderer {}

impl Renderer {
    fn paint(
        &mut self,
        gl: &glow::Context,
        viewport: egui::epaint::ViewportInPixels,
        screen: [u32; 2],
    ) -> Result<(), String> {
        let size = (viewport.width_px, viewport.height_px);
        if size.0 < 1 || size.1 < 1 {
            return Ok(());
        }
        unsafe {
            // mpv expects GL defaults instead of the painter's blend/scissor/program state.
            let draw = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::FRAMEBUFFER_SRGB);
            gl.use_program(None);
            gl.bind_vertex_array(None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, None);

            let fills_window = viewport.left_px == 0
                && viewport.from_bottom_px == 0
                && size == (screen[0] as i32, screen[1] as i32);
            if fills_window {
                if let Some(target) = self.target.take() {
                    target.destroy(gl);
                }
                let fbo = draw.map_or(0, |framebuffer| framebuffer.0.get() as c_int);
                let result = self.draw_frame(fbo, size, 0);
                gl.bind_framebuffer(glow::FRAMEBUFFER, draw);
                return result;
            }

            let resized = self
                .target
                .as_ref()
                .is_none_or(|target| target.size != size);
            if resized {
                if let Some(target) = self.target.take() {
                    target.destroy(gl);
                }
                let result = Target::new(gl, size);
                gl.bind_framebuffer(glow::FRAMEBUFFER, draw);
                self.target = Some(result?);
            }
            let target = self
                .target
                .as_ref()
                .ok_or("Video framebuffer is unavailable")?;
            let flags = (self.api.render_context_update)(self.handle.as_ptr());
            let result = if resized || flags & UPDATE_FRAME != 0 {
                self.render_frame(
                    target.framebuffer.0.get() as c_int,
                    size,
                    glow::RGBA8 as c_int,
                )
            } else {
                Ok(())
            };

            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(target.framebuffer));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw);
            let x = viewport.left_px;
            let y = viewport.from_bottom_px;
            if result.is_ok() {
                gl.blit_framebuffer(
                    0,
                    0,
                    size.0,
                    size.1,
                    x,
                    y,
                    x + size.0,
                    y + size.1,
                    glow::COLOR_BUFFER_BIT,
                    glow::NEAREST,
                );
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, draw);
            result
        }
    }

    fn draw_frame(&self, fbo: c_int, size: (i32, i32), format: c_int) -> Result<(), String> {
        unsafe { (self.api.render_context_update)(self.handle.as_ptr()) };
        self.render_frame(fbo, size, format)
    }

    fn render_frame(&self, fbo: c_int, size: (i32, i32), format: c_int) -> Result<(), String> {
        let mut framebuffer = GlFramebuffer {
            fbo,
            width: size.0,
            height: size.1,
            internal_format: format,
        };
        let mut block = 0 as c_int;
        let mut flip = 1 as c_int;
        let mut params = [
            Param::new(OPENGL_FBO, &mut framebuffer),
            Param::new(FLIP_Y, &mut flip),
            Param::new(BLOCK_FOR_TARGET_TIME, &mut block),
            Param::END,
        ];
        self.api.check(unsafe {
            (self.api.render_context_render)(self.handle.as_ptr(), params.as_mut_ptr())
        })
    }

    fn destroy(mut self, gl: Option<&glow::Context>) {
        unsafe {
            (self.api.render_context_set_update_callback)(
                self.handle.as_ptr(),
                None,
                ptr::null_mut(),
            );
            // eframe calls on_exit with the app's original OpenGL context current.
            (self.api.render_context_free)(self.handle.as_ptr());
        }
        if let (Some(gl), Some(target)) = (gl, self.target.take()) {
            target.destroy(gl);
        }
    }
}

pub(crate) struct Video(Arc<Mutex<Option<Renderer>>>);

impl Video {
    pub(crate) fn new(player: &Player, context: &egui::Context) -> Result<Self, String> {
        let mut resolver = Resolver::new()?;
        let mut init = GlInit {
            resolve: Resolver::resolve,
            context: ptr::from_mut(resolver.as_mut()).cast(),
        };
        let mut params = [
            Param::text(API_TYPE, c"opengl"),
            Param::new(OPENGL_INIT_PARAMS, &mut init),
            Param::END,
        ];
        let mut handle = ptr::null_mut();
        player
            .api
            .check(unsafe {
                (player.api.render_context_create)(&mut handle, player.raw(), params.as_mut_ptr())
            })
            .map_err(|err| format!("Cannot initialize libmpv's OpenGL renderer: {err}"))?;
        let handle = NonNull::new(handle).ok_or("libmpv returned no video renderer")?;
        let mut wake = Wake::new(context);
        unsafe {
            (player.api.render_context_set_update_callback)(
                handle.as_ptr(),
                Some(mpv::wake),
                wake.pointer(),
            );
        }
        Ok(Self(Arc::new(Mutex::new(Some(Renderer {
            api: player.api.clone(),
            handle,
            _resolver: resolver,
            _wake: wake,
            target: None,
            error: None,
        })))))
    }

    pub(crate) fn callback(&self, rect: egui::Rect) -> egui::PaintCallback {
        let renderer = self.0.clone();
        egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                if let Ok(mut guard) = renderer.lock()
                    && let Some(renderer) = guard.as_mut()
                    && let Err(error) =
                        renderer.paint(painter.gl(), info.viewport_in_pixels(), info.screen_size_px)
                {
                    renderer.error = Some(error);
                }
            })),
        }
    }

    pub(crate) fn take_error(&self) -> Option<String> {
        self.0.lock().ok()?.as_mut()?.error.take()
    }

    pub(crate) fn close(&self, gl: Option<&glow::Context>) {
        if let Ok(mut guard) = self.0.lock()
            && let Some(renderer) = guard.take()
        {
            renderer.destroy(gl);
        }
    }
}
