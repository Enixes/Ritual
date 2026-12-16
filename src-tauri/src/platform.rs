use crate::model::Bounds;

pub struct RawCapture {
    pub capture_type: String,
    pub application: String,
    pub executable: String,
    pub window_title: String,
    pub bounds: Bounds,
    pub png: Vec<u8>,
    pub uia_text: Option<String>,
}

#[cfg(windows)]
mod windows_capture {
    use super::*;
    use image::{DynamicImage, ImageFormat, RgbaImage};
    use std::{
        ffi::c_void,
        io::{Cursor, Read},
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    type Handle = *mut c_void;
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_pixels_per_meter: i32,
        y_pixels_per_meter: i32,
        clr_used: u32,
        clr_important: u32,
    }
    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colors: [u32; 1],
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> Handle;
        fn GetWindowRect(hwnd: Handle, rect: *mut Rect) -> i32;
        fn GetWindowTextW(hwnd: Handle, text: *mut u16, max: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: Handle, pid: *mut u32) -> u32;
        fn GetDC(hwnd: Handle) -> Handle;
        fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: u32,
            name: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(dc: Handle) -> Handle;
        fn CreateCompatibleBitmap(dc: Handle, width: i32, height: i32) -> Handle;
        fn SelectObject(dc: Handle, object: Handle) -> Handle;
        fn BitBlt(
            dest: Handle,
            dx: i32,
            dy: i32,
            width: i32,
            height: i32,
            src: Handle,
            sx: i32,
            sy: i32,
            rop: u32,
        ) -> i32;
        fn GetDIBits(
            dc: Handle,
            bitmap: Handle,
            start: u32,
            lines: u32,
            bits: *mut c_void,
            info: *mut BitmapInfo,
            usage: u32,
        ) -> i32;
        fn DeleteObject(object: Handle) -> i32;
        fn DeleteDC(dc: Handle) -> i32;
    }

    pub fn capture() -> Result<RawCapture, String> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return Err("No active window".into());
        }
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return Err("Cannot read active window bounds".into());
        }
        let width = (rect.right - rect.left).max(0) as u32;
        let height = (rect.bottom - rect.top).max(0) as u32;
        if width == 0
            || height == 0
            || width > 16000
            || height > 16000
            || (width as u64) * (height as u64) > 50_000_000
        {
            return Err("Invalid active window size".into());
        }
        let mut title = [0u16; 1024];
        let title_len =
            unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) }.max(0) as usize;
        let window_title = String::from_utf16_lossy(&title[..title_len]);
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        let executable = process_path(pid)?;
        let application = std::path::Path::new(&executable)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown app")
            .to_string();
        let png = screenshot(rect.left, rect.top, width, height)?;
        let uia_text = uia_text(hwnd as isize).ok();
        Ok(RawCapture {
            capture_type: "window".into(),
            application,
            executable,
            window_title,
            bounds: Bounds {
                x: rect.left,
                y: rect.top,
                width,
                height,
            },
            png,
            uia_text,
        })
    }
    pub fn foreground_executable() -> Result<String, String> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return Err("No active window".into());
        }
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        process_path(pid)
    }
    fn process_path(pid: u32) -> Result<String, String> {
        if pid == 0 {
            return Err("Cannot identify active application".into());
        }
        let handle = unsafe { OpenProcess(0x1000, 0, pid) };
        if handle.is_null() {
            return Err("Cannot identify active application".into());
        }
        let mut name = [0u16; 2048];
        let mut len = name.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, name.as_mut_ptr(), &mut len) };
        unsafe {
            CloseHandle(handle);
        }
        if ok == 0 {
            Err("Cannot identify active application".into())
        } else {
            Ok(String::from_utf16_lossy(&name[..len as usize]))
        }
    }
    fn screenshot(x: i32, y: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let screen = unsafe { GetDC(std::ptr::null_mut()) };
        if screen.is_null() {
            return Err("Cannot access display".into());
        }
        let memory = unsafe { CreateCompatibleDC(screen) };
        let bitmap = unsafe { CreateCompatibleBitmap(screen, width as i32, height as i32) };
        if memory.is_null() || bitmap.is_null() {
            unsafe {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                if !memory.is_null() {
                    DeleteDC(memory);
                }
                ReleaseDC(std::ptr::null_mut(), screen);
            }
            return Err("Cannot allocate screenshot".into());
        }
        let old = unsafe { SelectObject(memory, bitmap) };
        let copied = unsafe {
            BitBlt(
                memory,
                0,
                0,
                width as i32,
                height as i32,
                screen,
                x,
                y,
                0x00CC0020 | 0x40000000,
            )
        };
        let mut bgra = vec![0u8; width as usize * height as usize * 4];
        let mut info = BitmapInfo {
            header: BitmapInfoHeader {
                size: 40,
                width: width as i32,
                height: -(height as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pixels_per_meter: 0,
                y_pixels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        unsafe {
            SelectObject(memory, old);
        }
        let lines = if copied != 0 {
            unsafe {
                GetDIBits(
                    screen,
                    bitmap,
                    0,
                    height,
                    bgra.as_mut_ptr() as *mut c_void,
                    &mut info,
                    0,
                )
            }
        } else {
            0
        };
        unsafe {
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
        if lines == 0 {
            return Err("Screenshot failed".into());
        }
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        let rgba = RgbaImage::from_raw(width, height, bgra).ok_or("Invalid screenshot buffer")?;
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(rgba)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        Ok(png)
    }
    fn uia_text(hwnd: isize) -> Result<String, String> {
        // Bounded UIA walk. Failures never prevent the screenshot from being saved.
        let script = r#"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
$root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]__RITUAL_HWND__)
if ($null -eq $root) { exit 1 }
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
$queue = [System.Collections.Queue]::new()
$out = [System.Collections.Generic.List[string]]::new()
$queue.Enqueue($root)
$queued = 1
while ($queue.Count -gt 0) {
    $element = $queue.Dequeue()
    try { if ($element.Current.IsPassword) { continue } } catch { continue }
    try {
        $name = $element.Current.Name
        if ($name -and $name.Length -le 1000) { $out.Add($name) }
        $pattern = $null
        if ($element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) {
            $value = $pattern.Current.Value
            if ($value -and $value.Length -le 4000) { $out.Add($value) }
        }
    } catch { }
    try {
        if ($queued -lt 200) {
            $child = $walker.GetFirstChild($element)
            while ($null -ne $child -and $queued -lt 200) {
                $queue.Enqueue($child)
                $queued++
                if ($queued -lt 200) { $child = $walker.GetNextSibling($child) }
            }
        }
    } catch { }
}
$out -join "`n"
"#
        .replace("__RITUAL_HWND__", &hwnd.to_string());
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(0x08000000)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or("UI Automation output unavailable")?;
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 8192];
            while let Ok(n) = stdout.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if bytes.len() < 64_000 {
                    bytes.extend_from_slice(&chunk[..n.min(64_000 - bytes.len())]);
                }
            }
            bytes
        });
        let deadline = Instant::now() + Duration::from_millis(800);
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    return Err("UI Automation unavailable".into());
                }
                let bytes = reader.join().map_err(|_| "UI Automation output failed")?;
                return Ok(String::from_utf8_lossy(&bytes).into_owned());
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err("UI Automation timed out".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(windows)]
pub fn active_window() -> Result<RawCapture, String> {
    windows_capture::capture()
}
#[cfg(windows)]
pub fn foreground_executable() -> Result<String, String> {
    windows_capture::foreground_executable()
}
