//! Ce qui dépend du système : affichage des pixels, mémoire, ouverture de fichiers.

use winit::window::Window;

#[cfg(windows)]
mod imp {
    use super::Window;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, HDC, ReleaseDC, SetDIBitsToDevice,
    };
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
    use windows_sys::Win32::System::ProcessStatus::{
        K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW, SW_SHOWNORMAL};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        text.encode_wide().chain([0]).collect()
    }

    /// Copie directe vers la fenêtre : le système garde déjà l'image, on n'en stocke pas une deuxième.
    pub struct Surface(HWND);

    pub struct Frame {
        hwnd: HWND,
        dc: HDC,
        width: usize,
    }

    impl Surface {
        pub fn new(window: &std::rc::Rc<Window>) -> Result<Self, String> {
            match window.window_handle().map_err(|err| err.to_string())?.as_raw() {
                RawWindowHandle::Win32(handle) => Ok(Self(handle.hwnd.get() as HWND)),
                _ => Err("fenêtre inattendue".into()),
            }
        }

        pub fn begin(&mut self, width: usize, _height: usize) -> Frame {
            // SAFETY: la fenêtre vit plus longtemps que la surface ; `end` libère le contexte.
            Frame { hwnd: self.0, dc: unsafe { GetDC(self.0) }, width }
        }
    }

    impl Frame {
        pub fn rows(&mut self, top: usize, rows: usize, pixels: &[u32]) {
            assert_eq!(pixels.len(), self.width * rows);
            // SAFETY: BITMAPINFO n'est fait que d'entiers, zéro est une valeur valide.
            let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: self.width as i32,
                biHeight: -(rows as i32), // de haut en bas
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..info.bmiHeader
            };
            // SAFETY: `pixels` contient exactement largeur × lignes points de 32 bits (vérifié plus haut).
            unsafe {
                SetDIBitsToDevice(
                    self.dc,
                    0,
                    top as i32,
                    self.width as u32,
                    rows as u32,
                    0,
                    0,
                    0,
                    rows as u32,
                    pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                );
            }
        }

        pub fn end(self) {
            // SAFETY: rend le contexte obtenu dans `begin`.
            unsafe { ReleaseDC(self.hwnd, self.dc) };
        }
    }

    /// Rend au système les pages qui ne servent plus.
    pub fn trim_memory() {
        // SAFETY: appels sans pointeur, sur le processus courant.
        unsafe {
            HeapCompact(GetProcessHeap(), 0);
            K32EmptyWorkingSet(GetCurrentProcess());
        }
    }

    /// (mémoire vive occupée, mémoire privée réservée), en Ko.
    pub fn memory_kb() -> (usize, usize) {
        // SAFETY: la structure est à nous et sa taille est transmise.
        unsafe {
            let mut info: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut info).cast::<PROCESS_MEMORY_COUNTERS>(), size);
            (info.WorkingSetSize / 1024, info.PrivateUsage / 1024)
        }
    }

    pub fn open(target: &std::ffi::OsStr) -> bool {
        let (verb, target) = (wide("open".as_ref()), wide(target));
        // SAFETY: chaînes terminées par zéro, vivantes pendant l'appel.
        let code = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL) };
        code as usize > 32
    }

    pub fn fatal(message: &str) {
        let (text, title) = (wide(message.as_ref()), wide("Allium".as_ref()));
        // SAFETY: chaînes terminées par zéro, vivantes pendant l'appel.
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
    }
}

/// Version de développement (Linux) : même rendu, affiché avec softbuffer.
#[cfg(not(windows))]
mod imp {
    use super::Window;
    use std::num::NonZeroU32;
    use std::rc::Rc;

    pub struct Surface {
        inner: softbuffer::Surface<Rc<Window>, Rc<Window>>,
        screen: Vec<u32>,
    }

    pub struct Frame<'a> {
        surface: &'a mut Surface,
        width: usize,
    }

    impl Surface {
        pub fn new(window: &Rc<Window>) -> Result<Self, String> {
            let context = softbuffer::Context::new(window.clone()).map_err(|err| err.to_string())?;
            let inner = softbuffer::Surface::new(&context, window.clone()).map_err(|err| err.to_string())?;
            Ok(Self { inner, screen: Vec::new() })
        }

        pub fn begin(&mut self, width: usize, height: usize) -> Frame<'_> {
            self.screen.resize(width * height, 0);
            let size = |v: usize| NonZeroU32::new(v as u32).unwrap_or(NonZeroU32::MIN);
            let _ = self.inner.resize(size(width), size(height));
            Frame { surface: self, width }
        }
    }

    impl Frame<'_> {
        pub fn rows(&mut self, top: usize, _rows: usize, pixels: &[u32]) {
            let start = top * self.width;
            self.surface.screen[start..start + pixels.len()].copy_from_slice(pixels);
        }

        pub fn end(self) {
            if let Ok(mut buffer) = self.surface.inner.buffer_mut() {
                buffer.copy_from_slice(&self.surface.screen);
                let _ = buffer.present();
            }
        }
    }

    pub fn trim_memory() {}

    pub fn memory_kb() -> (usize, usize) {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let field = |name: &str| {
            let line = status.lines().find(|line| line.starts_with(name))?;
            line.split_whitespace().nth(1)?.parse().ok()
        };
        (field("VmRSS:").unwrap_or(0), field("RssAnon:").unwrap_or(0))
    }

    pub fn open(target: &std::ffi::OsStr) -> bool {
        std::process::Command::new("xdg-open").arg(target).spawn().is_ok()
    }

    pub fn fatal(message: &str) {
        eprintln!("{message}");
    }
}

pub use imp::*;

/// Ouvre un lien venu d'une réponse du modèle : seulement le web, jamais un fichier ou un programme.
pub fn open_link(url: &str) {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:") {
        open(url.as_ref());
    }
}
