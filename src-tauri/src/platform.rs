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
#[cfg(target_os = "linux")]
mod linux_capture {
    use super::*;
    use ashpd::desktop::screenshot::{AvailableTargets, Screenshot, ScreenshotProxy};
    use serde::Deserialize;
    use std::{
        fs,
        io::Read,
        os::unix::fs::OpenOptionsExt,
        path::Path,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ConnectionExt},
    };

    #[derive(Deserialize)]
    struct HyprWindow {
        address: String,
        class: String,
        title: String,
        pid: u32,
        at: [i32; 2],
        size: [u32; 2],
    }

    #[derive(Deserialize)]
    struct AtspiWindow {
        pid: u32,
        application: String,
        title: String,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    }

    struct WindowInfo {
        identity: String,
        pid: u32,
        application: String,
        executable: String,
        title: String,
        bounds: Bounds,
    }

    fn command_output(
        command: &mut Command,
        timeout: Duration,
        limit: usize,
    ) -> Result<Vec<u8>, String> {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdout = child.stdout.take().ok_or("Command output unavailable")?;
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                match stdout.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(count) if bytes.len() + count <= limit => {
                        bytes.extend_from_slice(&chunk[..count])
                    }
                    Ok(_) => return Err("Desktop command output is too large".to_string()),
                    Err(error) => return Err(error.to_string()),
                }
            }
            Ok(bytes)
        });
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                let bytes = reader
                    .join()
                    .map_err(|_| "Desktop command output failed")??;
                if !status.success() {
                    return Err("Desktop command failed".into());
                }
                return Ok(bytes);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err("Desktop command timed out".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn executable(pid: u32) -> Result<String, String> {
        if pid == 0 {
            return Err("Cannot identify active application".into());
        }
        Ok(fs::read_link(format!("/proc/{pid}/exe"))
            .map_err(|_| "Cannot identify active application")?
            .to_string_lossy()
            .into_owned())
    }

    fn checked_bounds(x: i32, y: i32, width: u32, height: u32) -> Result<Bounds, String> {
        if width == 0
            || height == 0
            || width > 16000
            || height > 16000
            || (width as u64) * (height as u64) > 50_000_000
        {
            return Err("Invalid active window size".into());
        }
        Ok(Bounds {
            x,
            y,
            width,
            height,
        })
    }

    fn hypr_window() -> Result<WindowInfo, String> {
        let output = command_output(
            Command::new("hyprctl").args(["activewindow", "-j"]),
            Duration::from_secs(3),
            64_000,
        )?;
        let window: HyprWindow =
            serde_json::from_slice(&output).map_err(|_| "Cannot read active Hyprland window")?;
        let bounds = checked_bounds(window.at[0], window.at[1], window.size[0], window.size[1])?;
        Ok(WindowInfo {
            identity: window.address,
            pid: window.pid,
            application: window.class,
            executable: executable(window.pid)?,
            title: window.title,
            bounds,
        })
    }

    fn atspi_window() -> Result<WindowInfo, String> {
        let output = command_output(
            Command::new("python3")
                .arg("-c")
                .arg(include_str!("atspi_active.py")),
            Duration::from_secs(3),
            16_000,
        )
        .map_err(|_| "Cannot identify the active Wayland app through accessibility")?;
        let window: AtspiWindow = serde_json::from_slice(&output)
            .map_err(|_| "Cannot identify the active Wayland app through accessibility")?;
        let bounds = checked_bounds(window.x, window.y, window.width, window.height)?;
        let exe = executable(window.pid)?;
        let application = if window.application.is_empty() {
            Path::new(&exe)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Unknown app")
                .to_string()
        } else {
            window.application
        };
        Ok(WindowInfo {
            identity: format!("atspi:{}:{}", window.pid, window.title),
            pid: window.pid,
            application,
            executable: exe,
            title: window.title,
            bounds,
        })
    }

    fn portal_screenshot() -> Result<Vec<u8>, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let uri = runtime.block_on(async {
            let portal = ScreenshotProxy::new().await.map_err(|e| e.to_string())?;
            let targets = portal.available_targets().await.map_err(|_| {
                "This Wayland screenshot portal cannot capture the active window".to_string()
            })?;
            if !targets.contains(AvailableTargets::ActiveWindow) {
                return Err(
                    "This Wayland screenshot portal cannot capture the active window".into(),
                );
            }
            let request = Screenshot::request()
                .target(AvailableTargets::ActiveWindow)
                .interactive(false)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            Ok::<String, String>(
                request
                    .response()
                    .map_err(|e| e.to_string())?
                    .uri()
                    .as_str()
                    .into(),
            )
        })?;
        read_portal_file(&uri)
    }

    fn desktop_name_is(name: &str, wanted: &str) -> bool {
        name.split(':')
            .any(|part| part.eq_ignore_ascii_case(wanted))
    }

    fn is_desktop_wayland(names: &[&str]) -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
            && ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"]
                .iter()
                .filter_map(|key| std::env::var(key).ok())
                .any(|name| names.iter().any(|wanted| desktop_name_is(&name, wanted)))
    }

    fn staged_screenshot(
        build_command: impl FnOnce(&Path) -> Command,
        failure: &str,
    ) -> Result<Vec<u8>, String> {
        // Desktop screenshot tools write a file. Keep their short-lived
        // plaintext output in a private tmpfs directory, never disk-backed /tmp.
        let staging = tempfile::Builder::new()
            .prefix("ritual-capture-")
            .tempdir_in("/dev/shm")
            .map_err(|_| "Cannot create private in-memory screenshot staging")?;
        let path = staging.path().join("capture.png");
        command_output(&mut build_command(&path), Duration::from_secs(10), 16_000)
            .map_err(|_| failure.to_string())?;
        let uri =
            url::Url::from_file_path(&path).map_err(|_| "Invalid in-memory screenshot path")?;
        read_portal_file(uri.as_str())
    }

    fn kde_screenshot() -> Result<Vec<u8>, String> {
        staged_screenshot(
            |path| {
                let mut command = Command::new("spectacle");
                command
                    .args([
                        "--background",
                        "--nonotify",
                        "--activewindow",
                        "--no-decoration",
                        "--no-shadow",
                        "--output",
                    ])
                    .arg(path);
                command
            },
            "KDE Spectacle could not capture the active window",
        )
    }

    fn gnome_screenshot() -> Result<Vec<u8>, String> {
        staged_screenshot(
            |path| {
                let mut command = Command::new("gdbus");
                command.args([
                    "call",
                    "--session",
                    "--dest",
                    "org.gnome.Shell.Screenshot",
                    "--object-path",
                    "/org/gnome/Shell/Screenshot",
                    "--method",
                    "org.gnome.Shell.Screenshot.ScreenshotWindow",
                    "false",
                    "false",
                    "false",
                ]);
                command.arg(path);
                command
            },
            "GNOME Shell denied active-window screenshot access",
        )
    }

    fn read_portal_file(uri: &str) -> Result<Vec<u8>, String> {
        let parsed = url::Url::parse(uri).map_err(|_| "Invalid screenshot portal URI")?;
        let path = parsed
            .to_file_path()
            .map_err(|_| "Screenshot portal did not return a local file")?;
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .map_err(|_| "Cannot open screenshot portal file")?;
        let metadata = file
            .metadata()
            .map_err(|_| "Screenshot portal file is unavailable")?;
        if !metadata.is_file() {
            return Err("Screenshot portal file is not a regular file".into());
        }
        // Drop the portal's plaintext pathname before decoding or validating its bytes.
        fs::remove_file(&path).map_err(|_| "Cannot remove screenshot portal file")?;
        if metadata.len() > 100_000_000 {
            return Err("Screenshot portal file is too large".into());
        }
        let mut png = Vec::new();
        file.take(100_000_001)
            .read_to_end(&mut png)
            .map_err(|_| "Cannot read screenshot portal file")?;
        if png.len() > 100_000_000 {
            return Err("Screenshot portal file is too large".into());
        }
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Screenshot portal file is not a PNG image".into());
        }
        Ok(png)
    }

    fn x11_window() -> Result<WindowInfo, String> {
        let (connection, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
        let root = connection.setup().roots[screen].root;
        let atom = |name: &str| -> Result<u32, String> {
            Ok(connection
                .intern_atom(false, name.as_bytes())
                .map_err(|e| e.to_string())?
                .reply()
                .map_err(|e| e.to_string())?
                .atom)
        };
        let property = |window: u32, name: &str| -> Result<Vec<u8>, String> {
            Ok(connection
                .get_property(false, window, atom(name)?, AtomEnum::ANY, 0, 1024)
                .map_err(|e| e.to_string())?
                .reply()
                .map_err(|e| e.to_string())?
                .value)
        };
        let active = connection
            .get_property(
                false,
                root,
                atom("_NET_ACTIVE_WINDOW")?,
                AtomEnum::WINDOW,
                0,
                1,
            )
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?;
        let window = active
            .value32()
            .and_then(|mut values| values.next())
            .ok_or("Cannot identify active X11 window")?;
        if window == 0 {
            return Err("Cannot identify active X11 window".into());
        }
        let pid_bytes = property(window, "_NET_WM_PID")?;
        let pid = u32::from_ne_bytes(
            pid_bytes
                .get(..4)
                .ok_or("Cannot identify active application")?
                .try_into()
                .map_err(|_| "Cannot identify active application")?,
        );
        let title_bytes = property(window, "_NET_WM_NAME")?;
        let title_bytes = if title_bytes.is_empty() {
            property(window, "WM_NAME")?
        } else {
            title_bytes
        };
        let title = String::from_utf8_lossy(&title_bytes).into_owned();
        let exe = executable(pid)?;
        let class = property(window, "WM_CLASS")?;
        let application = class
            .split(|byte| *byte == 0)
            .rfind(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).into_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| {
                std::path::Path::new(&exe)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("Unknown app")
                    .to_string()
            });
        let geometry = connection
            .get_geometry(window)
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?;
        let position = connection
            .translate_coordinates(window, root, 0, 0)
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?;
        let bounds = checked_bounds(
            position.dst_x.into(),
            position.dst_y.into(),
            geometry.width.into(),
            geometry.height.into(),
        )?;
        Ok(WindowInfo {
            identity: format!("0x{window:x}"),
            pid,
            application,
            executable: exe,
            title,
            bounds,
        })
    }

    fn is_hyprland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
            && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
    }

    fn window() -> Result<WindowInfo, String> {
        if is_hyprland() {
            hypr_window()
        } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            atspi_window()
        } else if std::env::var_os("DISPLAY").is_some() {
            x11_window()
        } else {
            Err("No supported Linux desktop session found".into())
        }
    }

    pub fn foreground_executable() -> Result<String, String> {
        Ok(window()?.executable)
    }

    pub fn capture() -> Result<RawCapture, String> {
        let current = window()?;
        let portal_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some() && !is_hyprland();
        let kde_wayland = portal_wayland && is_desktop_wayland(&["KDE", "plasma"]);
        let gnome_wayland = portal_wayland && is_desktop_wayland(&["GNOME"]);
        let png = if is_hyprland() {
            let geometry = format!(
                "{},{} {}x{}",
                current.bounds.x, current.bounds.y, current.bounds.width, current.bounds.height
            );
            command_output(
                Command::new("grim").args(["-s", "1", "-g", &geometry, "-"]),
                Duration::from_secs(10),
                100_000_000,
            )?
        } else if kde_wayland {
            kde_screenshot()?
        } else if gnome_wayland {
            gnome_screenshot().or_else(|_| portal_screenshot())?
        } else if portal_wayland {
            portal_screenshot()?
        } else {
            command_output(
                Command::new("import").args(["-window", &current.identity, "png:-"]),
                Duration::from_secs(10),
                100_000_000,
            )?
        };
        let reader = image::ImageReader::new(std::io::Cursor::new(&png))
            .with_guessed_format()
            .map_err(|_| "Screenshot is not a valid image")?;
        if reader.format() != Some(image::ImageFormat::Png) {
            return Err("Screenshot is not a PNG image".into());
        }
        let (image_width, image_height) = reader
            .into_dimensions()
            .map_err(|_| "Screenshot is not a valid image")?;
        checked_bounds(0, 0, image_width, image_height)?;
        if image_width != current.bounds.width || image_height != current.bounds.height {
            return Err("Screenshot dimensions changed during capture".into());
        }
        let after = window()?;
        if current.identity != after.identity
            || current.bounds != after.bounds
            || current.executable != after.executable
        {
            return Err("Active window changed during capture".into());
        }
        let uia_text = atspi_text(current.pid, &current.title);
        Ok(RawCapture {
            capture_type: "window".into(),
            application: current.application,
            executable: current.executable,
            window_title: current.title,
            bounds: current.bounds,
            png,
            uia_text,
        })
    }

    fn atspi_text(pid: u32, title: &str) -> Option<String> {
        if title.is_empty() {
            return None;
        }
        let output = command_output(
            Command::new("python3")
                .arg("-c")
                .arg(include_str!("atspi_text.py"))
                .arg(pid.to_string())
                .arg(title),
            Duration::from_secs(3),
            64_000,
        )
        .ok()?;
        let text = String::from_utf8(output).ok()?;
        (!text.trim().is_empty()).then_some(text)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn desktop_detection_accepts_desktop_lists() {
            assert!(desktop_name_is("KDE", "KDE"));
            assert!(desktop_name_is("X-KDE:KDE", "KDE"));
            assert!(desktop_name_is("plasma", "plasma"));
            assert!(desktop_name_is("GNOME", "GNOME"));
            assert!(!desktop_name_is("GNOME", "KDE"));
        }

        #[test]
        fn staged_screenshot_removes_plaintext_after_success_or_failure() {
            let saved_path = std::cell::RefCell::new(None);
            let png = staged_screenshot(
                |path| {
                    fs::write(path, b"\x89PNG\r\n\x1a\nexample").unwrap();
                    *saved_path.borrow_mut() = Some(path.to_path_buf());
                    Command::new("true")
                },
                "capture failed",
            )
            .unwrap();
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
            let path = saved_path.borrow().clone().unwrap();
            assert!(!path.exists());
            assert!(!path.parent().unwrap().exists());

            assert!(staged_screenshot(
                |path| {
                    fs::write(path, b"plaintext").unwrap();
                    *saved_path.borrow_mut() = Some(path.to_path_buf());
                    Command::new("false")
                },
                "capture failed",
            )
            .is_err());
            let path = saved_path.borrow().clone().unwrap();
            assert!(!path.exists());
            assert!(!path.parent().unwrap().exists());
        }

        #[test]
        fn portal_file_is_read_once_and_removed() {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("one shot.png");
            fs::write(&path, b"\x89PNG\r\n\x1a\nscreenshot bytes").unwrap();
            let uri = url::Url::from_file_path(&path).unwrap();
            assert_eq!(
                read_portal_file(uri.as_str()).unwrap(),
                b"\x89PNG\r\n\x1a\nscreenshot bytes"
            );
            assert!(!path.exists());
        }

        #[test]
        fn portal_file_rejects_nonlocal_and_symbolic_links() {
            assert!(read_portal_file("https://example.invalid/capture.png").is_err());
            let temp = tempfile::tempdir().unwrap();
            let original = temp.path().join("original.png");
            let link = temp.path().join("link.png");
            fs::write(&original, b"existing file").unwrap();
            std::os::unix::fs::symlink(&original, &link).unwrap();
            let uri = url::Url::from_file_path(&link).unwrap();
            assert!(read_portal_file(uri.as_str()).is_err());
            assert!(original.exists());
            assert!(link.exists());
        }

        #[test]
        fn portal_file_removes_invalid_and_oversized_plaintext() {
            let temp = tempfile::tempdir().unwrap();
            let invalid = temp.path().join("invalid.png");
            fs::write(&invalid, b"not a screenshot").unwrap();
            let uri = url::Url::from_file_path(&invalid).unwrap();
            assert!(read_portal_file(uri.as_str()).is_err());
            assert!(!invalid.exists());

            let oversized = temp.path().join("oversized.png");
            let file = fs::File::create(&oversized).unwrap();
            file.set_len(100_000_001).unwrap();
            let uri = url::Url::from_file_path(&oversized).unwrap();
            assert!(read_portal_file(uri.as_str()).is_err());
            assert!(!oversized.exists());
        }
    }
}

#[cfg(target_os = "linux")]
pub fn active_window() -> Result<RawCapture, String> {
    linux_capture::capture()
}
#[cfg(target_os = "linux")]
pub fn foreground_executable() -> Result<String, String> {
    linux_capture::foreground_executable()
}

#[cfg(all(test, target_os = "linux"))]
mod linux_live_tests {
    use super::*;
    use std::time::Duration;
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ConnectionExt, CreateWindowAux, PropMode, WindowClass},
        wrapper::ConnectionExt as _,
        COPY_DEPTH_FROM_PARENT,
    };

    #[test]
    #[ignore = "requires a live Linux desktop and permission to capture its active window"]
    fn active_window_capture_stays_in_memory_and_has_matching_metadata() {
        let capture = active_window().unwrap();
        assert!(capture.png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(!capture.executable.is_empty());
        assert!(!capture.application.is_empty());
        let image = image::load_from_memory(&capture.png).unwrap();
        assert_eq!(image.width(), capture.bounds.width);
        assert_eq!(image.height(), capture.bounds.height);
    }

    #[test]
    #[ignore = "run under xvfb-run with WAYLAND_DISPLAY unset"]
    fn x11_active_window_capture_preserves_identity_and_bounds() {
        let (connection, screen_index) = x11rb::connect(None).unwrap();
        let screen = &connection.setup().roots[screen_index];
        let window = connection.generate_id().unwrap();
        connection
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                window,
                screen.root,
                20,
                30,
                120,
                80,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new().background_pixel(screen.white_pixel),
            )
            .unwrap();
        let atom = |name: &str| {
            connection
                .intern_atom(false, name.as_bytes())
                .unwrap()
                .reply()
                .unwrap()
                .atom
        };
        connection
            .change_property32(
                PropMode::REPLACE,
                screen.root,
                atom("_NET_ACTIVE_WINDOW"),
                AtomEnum::WINDOW,
                &[window],
            )
            .unwrap();
        connection
            .change_property32(
                PropMode::REPLACE,
                window,
                atom("_NET_WM_PID"),
                AtomEnum::CARDINAL,
                &[std::process::id()],
            )
            .unwrap();
        connection
            .change_property8(
                PropMode::REPLACE,
                window,
                atom("_NET_WM_NAME"),
                atom("UTF8_STRING"),
                b"Ritual X11 test",
            )
            .unwrap();
        connection
            .change_property8(
                PropMode::REPLACE,
                window,
                atom("WM_CLASS"),
                AtomEnum::STRING,
                b"ritual\0RitualTest\0",
            )
            .unwrap();
        connection.map_window(window).unwrap();
        connection.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let capture = active_window().unwrap();
        assert_eq!(capture.window_title, "Ritual X11 test");
        assert_eq!(capture.application, "RitualTest");
        assert_eq!(
            capture.bounds,
            Bounds {
                x: 20,
                y: 30,
                width: 120,
                height: 80
            }
        );
        assert!(capture.png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn active_window() -> Result<RawCapture, String> {
    Err("Desktop capture is not supported on this platform yet".into())
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn foreground_executable() -> Result<String, String> {
    Err("Desktop capture is not supported on this platform yet".into())
}
