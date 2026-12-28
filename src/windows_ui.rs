use super::*;
use std::{
    any::Any,
    cell::RefCell,
    path::Path,
    time::{Duration, Instant},
};
use windows::{
    core::{implement, w, Ref, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINTL, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
        },
        Security::Credentials::{
            CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
            CRED_TYPE_GENERIC,
        },
        System::{
            Com::IDataObject,
            LibraryLoader::{
                GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                GET_MODULE_HANDLE_EX_FLAG_PIN,
            },
            Ole::{
                IDropTarget, IDropTarget_Impl, OleInitialize, OleUninitialize, RegisterDragDrop,
                RevokeDragDrop, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
            Threading::GetCurrentThreadId,
        },
        UI::{
            Input::KeyboardAndMouse::GetCapture,
            Shell::{
                BHID_DataObject, DefSubclassProc, IShellItem, RemoveWindowSubclass,
                SHCreateItemFromParsingName, SHDoDragDrop, SetWindowSubclass,
            },
            WindowsAndMessaging::*,
        },
    },
};

/// Hosts unload the plugin while a request can still be running. Its code has to outlive it.
pub fn stay_loaded() {
    let here = stay_loaded as *const () as *const u16;
    let flags = GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS;
    let _ = unsafe { GetModuleHandleExW(flags, PCWSTR(here), &mut Default::default()) };
}

pub const SIZES: [u32; 8] = [75, 100, 125, 150, 175, 200, 250, 300];

/// Interface size shared by the editor window and the panel drawn inside it.
pub struct View {
    /// Percent picked by the user, or 0 for automatic.
    choice: AtomicU32,
    percent: AtomicU32,
    /// Largest percent that fits the current screen.
    pub cap: AtomicU32,
    factor: AtomicF32,
    frame: AtomicIsize,
    pub typing: AtomicBool,
}

fn size_file() -> Option<std::path::PathBuf> {
    Some(Path::new(&std::env::var_os("APPDATA")?).join("Goa-Gen/interface-size.txt"))
}
fn cap_percent(w: i32, h: i32, factor: f32) -> u32 {
    let room = ((w - 32) as f32 / ui::WIDTH as f32).min((h - 110) as f32 / ui::HEIGHT as f32);
    ((room * 100. / factor).floor() as u32).max(40)
}
fn pick(choice: u32, cap: u32) -> u32 {
    if choice > 0 {
        return choice.min(cap);
    }
    [150, 125, 100]
        .into_iter()
        .find(|p| *p <= cap)
        .unwrap_or(cap)
}

impl View {
    pub fn load() -> Self {
        let saved = size_file().and_then(|f| std::fs::read_to_string(f).ok());
        Self {
            choice: AtomicU32::new(
                saved
                    .and_then(|s| s.trim().parse().ok())
                    .filter(|p| SIZES.contains(p))
                    .unwrap_or(0),
            ),
            percent: AtomicU32::new(100),
            cap: AtomicU32::new(100),
            factor: AtomicF32::new(1.),
            frame: AtomicIsize::new(0),
            typing: AtomicBool::new(false),
        }
    }
    pub fn choice(&self) -> u32 {
        self.choice.load(Relaxed)
    }
    pub fn percent(&self) -> u32 {
        self.percent.load(Relaxed)
    }
    /// Remember the size for every project, then resize once the current frame has finished.
    pub fn choose(&self, percent: u32) -> std::io::Result<()> {
        self.choice.store(percent, Relaxed);
        let hwnd = HWND(self.frame.load(Relaxed) as _);
        let _ = unsafe { PostMessageW(Some(hwnd), RESIZE, WPARAM(0), LPARAM(0)) };
        let file = size_file().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(file.parent().unwrap())?;
        std::fs::write(file, percent.to_string())
    }
    /// The size to use on the screen that shows `window`.
    fn wanted(&self, window: HWND) -> u32 {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let found = unsafe {
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY);
            GetMonitorInfoW(monitor, &mut info).as_bool()
        };
        if !found {
            return self.percent();
        }
        let r = info.rcWork;
        let cap = cap_percent(r.right - r.left, r.bottom - r.top, self.factor.load(Relaxed));
        self.cap.store(cap, Relaxed);
        pick(self.choice(), cap)
    }
    fn size(&self) -> (u32, u32) {
        let scale = self.percent();
        (ui::WIDTH * scale / 100, ui::HEIGHT * scale / 100)
    }
    fn scale(&self) -> f32 {
        self.factor.load(Relaxed) * self.percent() as f32 / 100.
    }
}

struct Inner(Box<dyn Editor>);
// The egui editor only holds atomics, locks and Arcs. nih-plug's trait just does not promise it.
unsafe impl Sync for Inner {}

/// Draws at the real pixel density for any interface size, instead of stretching a bitmap.
pub struct Scaled {
    inner: Arc<Inner>,
    view: Arc<View>,
    params: Arc<Parameters>,
}
impl Scaled {
    pub fn new(inner: Box<dyn Editor>, params: Arc<Parameters>) -> Self {
        let editor = Self {
            inner: Arc::new(Inner(inner)),
            view: params.view.clone(),
            params,
        };
        editor.set_scale_factor(1.);
        editor
    }
}
impl Editor for Scaled {
    fn size(&self) -> (u32, u32) {
        self.view.size()
    }
    fn set_scale_factor(&self, factor: f32) -> bool {
        // The inner editor refuses while it is open, so probe it before changing anything.
        if !factor.is_finite() || factor <= 0. || !self.inner.0.set_scale_factor(factor) {
            return false;
        }
        self.view.factor.store(factor, Relaxed);
        // The host asks for a size before it has a window, so assume the main screen for now.
        let size = self.view.wanted(HWND::default());
        self.view.percent.store(size, Relaxed);
        self.inner.0.set_scale_factor(self.view.scale())
    }
    fn spawn(
        &self,
        parent: ParentWindowHandle,
        context: Arc<dyn GuiContext>,
    ) -> Box<dyn Any + Send> {
        let ParentWindowHandle::Win32Hwnd(parent) = parent else {
            return self.inner.0.spawn(parent, context);
        };
        unsafe {
            let frame = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                0,
                0,
                0,
                Some(HWND(parent)),
                None,
                None,
                None,
            )
            .expect("the host window accepts child windows");
            let mut open = Box::new(Open {
                frame,
                inner: self.inner.clone(),
                view: self.view.clone(),
                params: self.params.clone(),
                context,
                handle: None,
                hook: SetWindowsHookExW(
                    WH_GETMESSAGE,
                    Some(keys_first),
                    None,
                    GetCurrentThreadId(),
                )
                .ok(),
            });
            open.fill();
            let refit = self.view.wanted(frame) != self.view.percent();
            let data = Box::into_raw(open) as usize;
            let _ = SetWindowSubclass(frame, Some(frame_proc), 1, data);
            self.view.frame.store(frame.0 as isize, Relaxed);
            FRAMES.with_borrow_mut(|all| all.push((frame.0 as isize, self.view.clone())));
            if refit {
                let _ = PostMessageW(Some(frame), RESIZE, WPARAM(0), LPARAM(0));
            }
            Box::new(Frame(frame.0 as isize))
        }
    }
    fn param_value_changed(&self, id: &str, value: f32) {
        self.inner.0.param_value_changed(id, value);
    }
    fn param_modulation_changed(&self, id: &str, value: f32) {
        self.inner.0.param_modulation_changed(id, value);
    }
    fn param_values_changed(&self) {
        self.inner.0.param_values_changed();
    }
}

const RESIZE: u32 = WM_APP + 1;

/// Closing the editor destroys the frame, and its last message frees `Open`.
struct Frame(isize);
impl Drop for Frame {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(HWND(self.0 as _)) };
    }
}

struct Open {
    frame: HWND,
    inner: Arc<Inner>,
    view: Arc<View>,
    params: Arc<Parameters>,
    context: Arc<dyn GuiContext>,
    handle: Option<Box<dyn Any + Send>>,
    hook: Option<HHOOK>,
}
impl Open {
    unsafe fn fill(&mut self) {
        let (w, h) = self.view.size();
        let factor = self.view.factor.load(Relaxed);
        let px = |v: u32| (v as f32 * factor).round() as i32;
        let _ = SetWindowPos(
            self.frame,
            None,
            0,
            0,
            px(w),
            px(h),
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let parent = ParentWindowHandle::Win32Hwnd(self.frame.0);
        self.handle = Some(self.inner.0.spawn(parent, self.context.clone()));
        if let Ok(child) = GetWindow(self.frame, GW_CHILD) {
            let _ = RevokeDragDrop(child);
            let _ = RegisterDragDrop(child, &IDropTarget::from(NoDrop));
            let pace = Box::into_raw(Box::new(Pace::new(self.params.clone())));
            let _ = SetWindowSubclass(child, Some(pace_proc), 1, pace as usize);
        }
    }
    /// The backend fixes its pixel density when it opens, so a new size needs a new inner window.
    unsafe fn resize(&mut self) {
        let (old, new) = (self.view.percent(), self.view.wanted(self.frame));
        if old == new {
            return;
        }
        self.view.percent.store(new, Relaxed);
        if !self.context.request_resize() {
            self.view.percent.store(old, Relaxed);
            return;
        }
        self.handle = None;
        if let Ok(child) = GetWindow(self.frame, GW_CHILD) {
            let _ = DestroyWindow(child);
        }
        self.inner.0.set_scale_factor(self.view.scale());
        self.fill();
    }
}

/// Decides which ticks of the frame timer draw. The framework draws on all of them, and some
/// graphics drivers keep a CPU core busy for most of the time between two frames.
struct Pace {
    params: Arc<Parameters>,
    /// Last message that was not a frame tick, such as mouse, keyboard or paint.
    touched: Instant,
    drawn: Instant,
    step: f32,
}
impl Pace {
    fn new(params: Arc<Parameters>) -> Self {
        let now = Instant::now();
        Self {
            params,
            touched: now,
            drawn: now,
            step: -1.,
        }
    }
    fn due(&mut self, now: Instant) -> bool {
        let step = self.params.step.load(Relaxed).floor();
        let busy = self.params.store.0.try_lock().is_some_and(|w| w.busy);
        // Long enough for tooltips and menu animations to finish after the last movement.
        let active = now - self.touched < Duration::from_secs(1);
        // Changes made elsewhere, such as automation or a finished request, show within half a second.
        let wait = Duration::from_millis(if busy { 100 } else { 500 });
        let due = active || step != self.step || now - self.drawn >= wait;
        if due {
            self.step = step;
            self.drawn = now;
        }
        due
    }
}
unsafe extern "system" fn pace_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let pace = data as *mut Pace;
    match msg {
        WM_TIMER if !(*pace).due(Instant::now()) => return LRESULT(0),
        WM_TIMER => {}
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(pace_proc), id);
            drop(Box::from_raw(pace));
        }
        _ => (*pace).touched = Instant::now(),
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

unsafe extern "system" fn frame_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    match msg {
        RESIZE => {
            (*(data as *mut Open)).resize();
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(frame_proc), id);
            let open = Box::from_raw(data as *mut Open);
            if let Some(hook) = open.hook {
                let _ = UnhookWindowsHookEx(hook);
            }
            FRAMES.with_borrow_mut(|all| all.retain(|(h, _)| *h != hwnd.0 as isize));
            let frame = &open.view.frame;
            let _ = frame.compare_exchange(hwnd.0 as isize, 0, Relaxed, Relaxed);
            drop(open);
            DefSubclassProc(hwnd, msg, wp, lp)
        }
        _ => DefSubclassProc(hwnd, msg, wp, lp),
    }
}

/// Hosts such as FL Studio read the keyboard for shortcuts before a plugin window sees it. While
/// one of our text fields is active, deliver its keys here and leave the host an empty message.
unsafe extern "system" fn keys_first(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && wp.0 == PM_REMOVE.0 as usize {
        let msg = &mut *(lp.0 as *mut MSG);
        if (WM_KEYFIRST..=WM_KEYLAST).contains(&msg.message) && typing_in(msg.hwnd) {
            let key = *msg;
            msg.message = WM_NULL;
            msg.wParam = WPARAM(0);
            msg.lParam = LPARAM(0);
            let _ = TranslateMessage(&key);
            DispatchMessageW(&key);
        }
    }
    CallNextHookEx(None, code, wp, lp)
}
thread_local! {
    // This plugin's open frames. Windows from other plugins are never in it.
    static FRAMES: RefCell<Vec<(isize, Arc<View>)>> = const { RefCell::new(Vec::new()) };
}
fn typing_in(hwnd: HWND) -> bool {
    let frame = unsafe { GetParent(hwnd) }.map_or(0, |h| h.0 as isize);
    FRAMES.with_borrow(|all| {
        all.iter()
            .any(|(h, view)| *h == frame && view.typing.load(Relaxed))
    })
}

// API keys live in Windows Credential Manager, encrypted for this Windows user.
fn target(p: ai::Provider) -> HSTRING {
    format!("Goa-Gen AI MIDI/{}", p.name()).into()
}
pub fn load_key(p: ai::Provider) -> Option<String> {
    unsafe {
        let mut found = std::ptr::null_mut();
        CredReadW(&target(p), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let c = &*found;
        let blob = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let key = String::from_utf8(blob.to_vec()).ok();
        CredFree(found as _);
        key
    }
}
/// An empty key removes the stored one.
pub fn save_key(p: ai::Provider, key: &str) -> windows::core::Result<()> {
    let name = target(p);
    unsafe {
        if key.is_empty() {
            let result = CredDeleteW(&name, CRED_TYPE_GENERIC, None);
            // Failing to remove a key that was never stored is fine.
            return if load_key(p).is_some() { result } else { Ok(()) };
        }
        CredWriteW(
            &CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(name.as_ptr() as _),
                CredentialBlobSize: key.len() as u32,
                CredentialBlob: key.as_ptr() as _,
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            },
            0,
        )
    }
}

/// Refuses drops on the editor. The window library's own target misreads the file list and
/// crashes the host as soon as a file is dragged over it, which includes our own MIDI.
#[implement(IDropTarget)]
struct NoDrop;
impl IDropTarget_Impl for NoDrop_Impl {
    fn DragEnter(
        &self,
        _: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.DragOver(keys, at, effect)
    }
    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        unsafe { *effect = DROPEFFECT_NONE };
        Ok(())
    }
    fn DragLeave(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn Drop(
        &self,
        _: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        self.DragOver(keys, at, effect)
    }
}

fn data_object(path: &Path) -> windows::core::Result<IDataObject> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        item.BindToHandler(None, &BHID_DataObject)
    }
}

struct Pending {
    path: tempfile::TempPath,
    params: Arc<Parameters>,
}

// OLE runs a nested message loop. Start it after baseview has returned from on_frame.
pub fn queue(path: tempfile::TempPath, params: Arc<Parameters>) -> Result<(), &'static str> {
    unsafe {
        let hwnd = GetCapture();
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class);
        if !String::from_utf16_lossy(&class[..len as usize]).starts_with("Baseview-") {
            return Err("Hold the left mouse button and drag from a MIDI control.");
        }
        let msg = RegisterWindowMessageW(w!("GoaGen.MidiDrag.1"));
        if msg == 0 {
            return Err("Could not register MIDI drag.");
        }
        let pending = Box::new(Pending { path, params });
        let ptr = Box::into_raw(pending) as usize;
        if !SetWindowSubclass(hwnd, Some(start_drag), ptr, msg as usize).as_bool() {
            drop(Box::from_raw(ptr as *mut Pending));
            return Err("Could not start MIDI drag.");
        }
        if PostMessageW(Some(hwnd), msg, WPARAM(ptr), LPARAM(0)).is_err() {
            if RemoveWindowSubclass(hwnd, Some(start_drag), ptr).as_bool() {
                drop(Box::from_raw(ptr as *mut Pending));
            }
            return Err("Could not schedule MIDI drag.");
        }
        Ok(())
    }
}

unsafe extern "system" fn start_drag(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    registered: usize,
) -> LRESULT {
    if (msg as usize != registered || wp.0 != id) && msg != WM_NCDESTROY {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    if !RemoveWindowSubclass(hwnd, Some(start_drag), id).as_bool() {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    // The one-shot subclass owns this allocation until dispatch or window destruction.
    let pending = Box::from_raw(id as *mut Pending);
    if msg == WM_NCDESTROY {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    if GetCapture() != hwnd {
        return LRESULT(0);
    }
    // Finish the editor's pointer gesture before handing capture to OLE.
    SendMessageW(hwnd, WM_LBUTTONUP, None, None);
    let result = OleInitialize(None).and_then(|_| {
        let result = data_object(&pending.path)
            .and_then(|data| SHDoDragDrop(Some(hwnd), &data, None, DROPEFFECT_COPY));
        OleUninitialize();
        result
    });
    let mut w = pending.params.store.0.lock();
    w.error = result.is_err();
    w.status = match result {
        Ok(DROPEFFECT_COPY) => {
            w.drag_files.push(pending.path);
            "MIDI copied to target".into()
        }
        Ok(_) => "MIDI drag cancelled".into(),
        Err(_) => "MIDI drag unavailable in this host. Use Export MIDI.".into(),
    };
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::CF_HDROP;
    #[test]
    fn interface_size_follows_the_choice_but_always_fits() {
        let cap = cap_percent(1366, 728, 1.25);
        let scale = pick(0, cap) as f32 * 0.0125;
        assert!(scale * 704. <= 618. && scale * 1120. <= 1334.);
        assert_eq!(pick(300, cap), cap);
        assert_eq!(pick(0, cap_percent(1920, 1040, 1.)), 125);
        assert_eq!(pick(250, cap_percent(3840, 2120, 1.)), 250);
    }
    unsafe extern "system" fn count(hwnd: HWND, found: LPARAM) -> windows::core::BOOL {
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        if String::from_utf16_lossy(&class[..len]).starts_with("nih-event-loop") {
            *(found.0 as *mut u32) += 1;
        }
        true.into()
    }
    /// Windows the framework opened on this thread. One left behind crashes the host later.
    fn hidden_windows() -> u32 {
        let mut found = 0u32;
        let out = LPARAM(&mut found as *mut u32 as isize);
        let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(count), out) };
        found
    }
    #[test]
    fn dragging_a_file_over_and_closing_leave_nothing_to_crash_the_host() {
        use nih_plug::wrapper::vst3::{
            vst3_sys::{gui::IPlugView, vst::IEditController, VstPtr},
            Wrapper,
        };
        use windows::core::Interface;
        unsafe {
            OleInitialize(None).unwrap();
            let host = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1200,
                800,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let plugin = Wrapper::<GoaGen>::new();
            let view = plugin.create_view(c"editor".as_ptr());
            let view = VstPtr::<dyn IPlugView>::owned(view as *mut _).unwrap();
            assert_eq!(view.attached(host.0, c"HWND".as_ptr()), 0);
            let mut editor = host;
            while let Ok(child) = GetWindow(editor, GW_CHILD) {
                editor = child;
            }

            let path = midi::drag_file(&Project::default().song, 145, None).unwrap();
            let data = data_object(&path).unwrap();
            let raw = GetPropW(editor, w!("OleDropTargetInterface")).0;
            let target = IDropTarget::from_raw_borrowed(&raw).expect("the editor takes drags");
            let mut effect = DROPEFFECT_COPY;
            let at = POINTL { x: 9, y: 9 };
            target
                .DragEnter(&data, MODIFIERKEYS_FLAGS(1), at, &mut effect)
                .unwrap();
            assert_eq!(effect, DROPEFFECT_NONE);
            target.DragLeave().unwrap();

            assert_eq!(hidden_windows(), 1);
            view.removed();
            drop(view);
            drop(plugin);
            assert_eq!(hidden_windows(), 0);
            let _ = DestroyWindow(host);
            drop(data);
            OleUninitialize();
        }
    }
    #[test]
    fn an_idle_window_rests_and_wakes_for_input_playback_and_requests() {
        let params = GoaGen::default().params;
        let mut pace = Pace::new(params.clone());
        let start = pace.touched;
        // Frames drawn in one second of 15 ms ticks.
        let mut second = |from: u64, each: &dyn Fn(u64)| {
            (from..from + 66)
                .filter(|tick| {
                    each(*tick);
                    pace.due(start + Duration::from_millis(tick * 15))
                })
                .count()
        };
        assert_eq!(second(0, &|_| ()), 66);
        assert!(second(100, &|_| ()) <= 3);
        params.store.0.lock().busy = true;
        assert!((8..=11).contains(&second(200, &|_| ())));
        params.store.0.lock().busy = false;
        let playing = second(300, &|tick| params.step.store(tick as f32 * 0.15, Relaxed));
        assert!((9..=13).contains(&playing));
        pace.touched = start + Duration::from_secs(6);
        assert!(pace.due(pace.touched));
    }
    #[test]
    fn abandoned_drag_drops_file() {
        let plugin = GoaGen::default();
        let pending = Pending {
            path: midi::drag_file(&Project::default().song, 145, Some(5)).unwrap(),
            params: plugin.params.clone(),
        };
        let path = pending.path.to_path_buf();
        assert!(path.exists());
        drop(pending);
        assert!(!path.exists());
    }
    #[test]
    fn shell_offers_midi_as_file_drop() {
        let p = Project::default();
        let path = midi::drag_file(&p.song, 145, Some(5)).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..12], b"MThd\0\0\0\x06\0\x01\0\x01");
        assert!(bytes.windows(8).any(|s| s == b"303/ACID"));
        unsafe {
            OleInitialize(None).unwrap();
            let data = data_object(&path).unwrap();
            let format = FORMATETC {
                cfFormat: CF_HDROP.0,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            assert!(data.QueryGetData(&format).is_ok());
            drop(data);
            OleUninitialize();
        }
    }
}
