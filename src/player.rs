use super::*;
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        Media::MediaFoundation::*,
        System::{
            Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0_0},
            Variant::VT_I8,
        },
    },
};

// Load the optional Windows media component only when preview is requested.
pub struct Player(IMFPMediaPlayer);
impl Player {
    pub unsafe fn open(hwnd: HWND, path: &Path) -> Option<Self> {
        static LIB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let module = *LIB.get_or_init(|| {
            LoadLibraryExW(
                wide("mfplay.dll").as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            ) as usize
        }) as HMODULE;
        if module.is_null() {
            return None;
        }
        type Create = unsafe extern "system" fn(
            PCWSTR,
            i32,
            u32,
            *mut std::ffi::c_void,
            HWND,
            *mut *mut std::ffi::c_void,
        ) -> i32;
        let create: Create = std::mem::transmute(GetProcAddress(
            module,
            c"MFPCreateMediaPlayer".as_ptr().cast(),
        )?);
        let mut raw = null_mut();
        let path = wide(&path.to_string_lossy());
        if create(PCWSTR(path.as_ptr()), 0, 0, null_mut(), hwnd, &mut raw) < 0 || raw.is_null() {
            return None;
        }
        Some(Self(IMFPMediaPlayer::from_raw(raw)))
    }
    pub unsafe fn seek(&self, ms: u64) -> bool {
        let mut v = PROPVARIANT::default();
        let mut data = PROPVARIANT_0_0::default();
        data.vt = VT_I8;
        data.Anonymous.hVal = ms as i64 * 10000;
        v.Anonymous.Anonymous = std::mem::ManuallyDrop::new(data);
        self.0.SetPosition(&MFP_POSITIONTYPE_100NS, &v).is_ok()
    }
    pub unsafe fn position(&self) -> Option<u64> {
        let p = self.0.GetPosition(&MFP_POSITIONTYPE_100NS).ok()?;
        Some(p.Anonymous.Anonymous.Anonymous.hVal.max(0) as u64 / 10000)
    }
    pub unsafe fn play(&self) -> bool {
        self.0.Play().is_ok()
    }
    pub unsafe fn pause(&self) {
        let _ = self.0.Pause();
    }
    pub unsafe fn ended(&self) -> bool {
        self.0
            .GetState()
            .is_ok_and(|s| s == MFP_MEDIAPLAYER_STATE_STOPPED)
    }
    pub unsafe fn refresh(&self) {
        let _ = self.0.UpdateVideo();
    }
    pub unsafe fn volume(&self, v: f32) {
        let _ = self.0.SetVolume(v);
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Shutdown();
        }
    }
}
