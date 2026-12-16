use crate::smtc::MediaControlAction;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use tonedeaf_core::traits::PlaybackStatus;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THUMBBUTTON,
    THUMBBUTTONFLAGS, THUMBBUTTONMASK, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED,
    THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, RegisterWindowMessageW, HICON, ICONINFO, WM_COMMAND,
    WM_NCDESTROY,
};

const BTN_PREV: u32 = 101;
const BTN_PLAY_PAUSE: u32 = 102;
const BTN_NEXT: u32 = 103;
const SUBCLASS_ID: usize = 0x5444_5442;

enum TaskbarCmd {
    SetStatus(PlaybackStatus),
    SetProgress { position_ms: u64, duration_ms: u64 },
    SetTooltip(String),
    Reattach,
    Shutdown,
}

/// Windows taskbar thumbnail buttons (Prev / Play-Pause / Next) and taskbar progress bar.
pub struct WindowsTaskbarBridge {
    tx: Option<Sender<TaskbarCmd>>,
}

impl Default for WindowsTaskbarBridge {
    fn default() -> Self {
        Self { tx: None }
    }
}

struct SubclassContext {
    on_action: Arc<dyn Fn(MediaControlAction) + Send + Sync>,
    tx: Sender<TaskbarCmd>,
    taskbar_created_msg: u32,
}

unsafe extern "system" fn taskbar_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    dw_ref_data: usize,
) -> LRESULT {
    if dw_ref_data != 0 {
        let ctx = &*(dw_ref_data as *const SubclassContext);
        if msg == ctx.taskbar_created_msg && msg != 0 {
            let _ = ctx.tx.send(TaskbarCmd::Reattach);
        } else if msg == WM_COMMAND {
            let hi = ((wparam.0 >> 16) & 0xFFFF) as u32;
            let lo = (wparam.0 & 0xFFFF) as u32;
            if hi == THBN_CLICKED {
                match lo {
                    BTN_PREV => (ctx.on_action)(MediaControlAction::Previous),
                    BTN_PLAY_PAUSE => (ctx.on_action)(MediaControlAction::TogglePlayPause),
                    BTN_NEXT => (ctx.on_action)(MediaControlAction::Next),
                    _ => {}
                }
            }
        } else if msg == WM_NCDESTROY {
            let _ = Box::from_raw(dw_ref_data as *mut SubclassContext);
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

impl WindowsTaskbarBridge {
    /// Attaches `ITaskbarList3` + window subclass on the calling UI thread.
    pub fn attach<F>(hwnd_raw: isize, on_action: F) -> Self
    where
        F: Fn(MediaControlAction) + Send + Sync + 'static,
    {
        if hwnd_raw == 0 {
            return Self::default();
        }
        let (tx, rx) = mpsc::channel();
        let on_action_arc: Arc<dyn Fn(MediaControlAction) + Send + Sync> = Arc::new(on_action);

        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
        let ctx = Box::new(SubclassContext {
            on_action: Arc::clone(&on_action_arc),
            tx: tx.clone(),
            taskbar_created_msg,
        });
        let raw_ptr = Box::into_raw(ctx) as usize;
        let subclass_ok = unsafe { SetWindowSubclass(hwnd, Some(taskbar_subclass_proc), SUBCLASS_ID, raw_ptr) };
        if !subclass_ok.as_bool() {
            unsafe {
                drop(Box::from_raw(raw_ptr as *mut SubclassContext));
            }
        }

        let spawn_res = thread::Builder::new()
            .name("tonedeaf-windows-taskbar".into())
            .spawn(move || taskbar_worker(hwnd_raw, rx));

        match spawn_res {
            Ok(_) => Self { tx: Some(tx) },
            Err(err) => {
                eprintln!("Failed to spawn taskbar thread: {err}");
                Self { tx: None }
            }
        }
    }

    pub fn set_status(&self, status: PlaybackStatus) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TaskbarCmd::SetStatus(status));
        }
    }

    pub fn set_progress(&self, position_ms: u64, duration_ms: u64) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TaskbarCmd::SetProgress {
                position_ms,
                duration_ms,
            });
        }
    }

    pub fn set_tooltip(&self, text: &str) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TaskbarCmd::SetTooltip(text.to_string()));
        }
    }
}

impl Drop for WindowsTaskbarBridge {
    fn drop(&mut self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(TaskbarCmd::Shutdown);
        }
    }
}

#[derive(Clone, Copy)]
enum GlyphKind {
    Prev,
    Play,
    Pause,
    Next,
}

fn create_glyph_icon(kind: GlyphKind) -> Option<HICON> {
    const W: i32 = 16;
    const H: i32 = 16;
    let mut pixels = vec![0u32; (W * H) as usize];

    let mut set_px = |x: i32, y: i32| {
        if (0..W).contains(&x) && (0..H).contains(&y) {
            // BGRA white opaque: 0xFFFFFFFF
            pixels[(y * W + x) as usize] = 0xFFFF_FFFF;
        }
    };

    match kind {
        GlyphKind::Play => {
            // Right-pointing triangle x: 5..=12, y centered at 7.5
            for x in 5..=12 {
                let progress = (x - 5) as f32 / 7.0;
                let half = (1.0 - progress) * 5.0;
                let y0 = (7.5 - half).round() as i32;
                let y1 = (7.5 + half).round() as i32;
                for y in y0..=y1 {
                    set_px(x, y);
                }
            }
        }
        GlyphKind::Pause => {
            for y in 3..=12 {
                for x in 4..=6 {
                    set_px(x, y);
                }
                for x in 9..=11 {
                    set_px(x, y);
                }
            }
        }
        GlyphKind::Prev => {
            for y in 3..=12 {
                set_px(3, y);
                set_px(4, y);
            }
            for x in 6..=12 {
                let progress = (12 - x) as f32 / 6.0;
                let half = (1.0 - progress) * 4.5;
                let y0 = (7.5 - half).round() as i32;
                let y1 = (7.5 + half).round() as i32;
                for y in y0..=y1 {
                    set_px(x, y);
                }
            }
        }
        GlyphKind::Next => {
            for y in 3..=12 {
                set_px(11, y);
                set_px(12, y);
            }
            for x in 3..=9 {
                let progress = (x - 3) as f32 / 6.0;
                let half = (1.0 - progress) * 4.5;
                let y0 = (7.5 - half).round() as i32;
                let y1 = (7.5 + half).round() as i32;
                for y in y0..=y1 {
                    set_px(x, y);
                }
            }
        }
    }

    unsafe {
        let color_bmp: HBITMAP = CreateBitmap(W, H, 1, 32, Some(pixels.as_ptr() as *const _));
        if color_bmp.is_invalid() {
            return None;
        }
        let mask_bytes = vec![0u8; ((W * H) / 8) as usize];
        let mask_bmp: HBITMAP = CreateBitmap(W, H, 1, 1, Some(mask_bytes.as_ptr() as *const _));
        if mask_bmp.is_invalid() {
            let _ = DeleteObject(color_bmp.into());
            return None;
        }
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color_bmp.into());
        let _ = DeleteObject(mask_bmp.into());
        icon
    }
}

fn fill_tooltip(dst: &mut [u16; 260], text: &str) {
    dst.fill(0);
    for (i, ch) in text.encode_utf16().take(259).enumerate() {
        dst[i] = ch;
    }
}

fn build_buttons(
    prev_icon: HICON,
    play_pause_icon: HICON,
    next_icon: HICON,
    playing: bool,
) -> [THUMBBUTTON; 3] {
    let mut b0 = THUMBBUTTON {
        dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
        iId: BTN_PREV,
        iBitmap: 0,
        hIcon: prev_icon,
        szTip: [0; 260],
        dwFlags: THUMBBUTTONFLAGS(THBF_ENABLED.0),
    };
    fill_tooltip(&mut b0.szTip, "Previous");

    let mut b1 = THUMBBUTTON {
        dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
        iId: BTN_PLAY_PAUSE,
        iBitmap: 0,
        hIcon: play_pause_icon,
        szTip: [0; 260],
        dwFlags: THUMBBUTTONFLAGS(THBF_ENABLED.0),
    };
    fill_tooltip(&mut b1.szTip, if playing { "Pause" } else { "Play" });

    let mut b2 = THUMBBUTTON {
        dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
        iId: BTN_NEXT,
        iBitmap: 0,
        hIcon: next_icon,
        szTip: [0; 260],
        dwFlags: THUMBBUTTONFLAGS(THBF_ENABLED.0),
    };
    fill_tooltip(&mut b2.szTip, "Next");

    [b0, b1, b2]
}

fn taskbar_worker(hwnd_raw: isize, rx: mpsc::Receiver<TaskbarCmd>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let taskbar: ITaskbarList3 =
        match unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) } {
            Ok(t) => t,
            Err(_) => {
                unsafe { CoUninitialize() };
                return;
            }
        };
    if unsafe { taskbar.HrInit() }.is_err() {
        unsafe { CoUninitialize() };
        return;
    }

    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let prev_icon = create_glyph_icon(GlyphKind::Prev).unwrap_or_default();
    let play_icon = create_glyph_icon(GlyphKind::Play).unwrap_or_default();
    let pause_icon = create_glyph_icon(GlyphKind::Pause).unwrap_or_default();
    let next_icon = create_glyph_icon(GlyphKind::Next).unwrap_or_default();

    let mut is_playing = false;
    let initial = build_buttons(prev_icon, play_icon, next_icon, false);
    let _ = unsafe { taskbar.ThumbBarAddButtons(hwnd, &initial) };

    while let Ok(cmd) = rx.recv() {
        match cmd {
            TaskbarCmd::Shutdown => break,
            TaskbarCmd::Reattach => {
                let btns = build_buttons(
                    prev_icon,
                    if is_playing { pause_icon } else { play_icon },
                    next_icon,
                    is_playing,
                );
                let _ = unsafe { taskbar.ThumbBarAddButtons(hwnd, &btns) };
            }
            TaskbarCmd::SetStatus(status) => {
                is_playing = status == PlaybackStatus::Playing;
                let mut b1 = THUMBBUTTON {
                    dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
                    iId: BTN_PLAY_PAUSE,
                    iBitmap: 0,
                    hIcon: if is_playing { pause_icon } else { play_icon },
                    szTip: [0; 260],
                    dwFlags: THUMBBUTTONFLAGS(THBF_ENABLED.0),
                };
                fill_tooltip(&mut b1.szTip, if is_playing { "Pause" } else { "Play" });
                let _ = unsafe { taskbar.ThumbBarUpdateButtons(hwnd, &[b1]) };

                let flag = match status {
                    PlaybackStatus::Playing => TBPF_NORMAL,
                    PlaybackStatus::Paused => TBPF_PAUSED,
                    PlaybackStatus::Stopped => TBPF_NOPROGRESS,
                };
                let _ = unsafe { taskbar.SetProgressState(hwnd, flag) };
            }
            TaskbarCmd::SetProgress {
                position_ms,
                duration_ms,
            } => {
                if duration_ms > 0 {
                    let _ = unsafe { taskbar.SetProgressValue(hwnd, position_ms.min(duration_ms), duration_ms) };
                } else {
                    let _ = unsafe { taskbar.SetProgressState(hwnd, TBPF_NOPROGRESS) };
                }
            }
            TaskbarCmd::SetTooltip(text) => {
                let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
                let _ = unsafe { taskbar.SetThumbnailTooltip(hwnd, PCWSTR(wide.as_ptr())) };
            }
        }
    }

    unsafe {
        if !prev_icon.is_invalid() {
            let _ = DestroyIcon(prev_icon);
        }
        if !play_icon.is_invalid() {
            let _ = DestroyIcon(play_icon);
        }
        if !pause_icon.is_invalid() {
            let _ = DestroyIcon(pause_icon);
        }
        if !next_icon.is_invalid() {
            let _ = DestroyIcon(next_icon);
        }
        CoUninitialize();
    }
}
