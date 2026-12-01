//! Session-local primary ownership and one-way activation requests.
use crate::platform::wide;
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
    sync::{Arc, mpsc},
    thread,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForMultipleObjects},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Brightness,
    Settings,
}

struct Signals {
    settings: OwnedHandle,
    brightness: OwnedHandle,
}

pub struct Instance {
    _mutex: OwnedHandle,
    signals: Arc<Signals>,
}

impl Instance {
    pub fn acquire(demo: bool, open: Option<Open>) -> io::Result<Option<Self>> {
        let name = if demo {
            "Local\\MultiMonitorBrightness.Demo"
        } else {
            "Local\\MultiMonitorBrightness.App"
        };
        Self::acquire_named(name, open)
    }

    fn acquire_named(name: &str, open: Option<Open>) -> io::Result<Option<Self>> {
        // Keep both events alive before testing the mutex. A second process can
        // signal during cold startup, even before the primary attaches its listener.
        let signals = Signals {
            settings: event(Some(&wide(&format!("{name}.Settings"))))?,
            brightness: event(Some(&wide(&format!("{name}.Brightness"))))?,
        };
        let name = wide(name);
        // SAFETY: The name is NUL-terminated. Last-error is read before another Win32 call.
        let (handle, existed) = unsafe {
            let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
            (handle, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        let mutex = owned(handle)?;
        if existed {
            match open {
                Some(Open::Brightness) => signal(&signals.brightness)?,
                Some(Open::Settings) => signal(&signals.settings)?,
                None => {}
            }
            return Ok(None);
        }
        Ok(Some(Self {
            _mutex: mutex,
            signals: Arc::new(signals),
        }))
    }

    pub fn listen(&self, ctx: egui::Context) -> io::Result<Listener> {
        let stop = Arc::new(event(None)?);
        let worker_stop = Arc::clone(&stop);
        let signals = Arc::clone(&self.signals);
        let (sender, events) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("instance-activation".into())
            .spawn(move || {
                let handles = [
                    worker_stop.as_raw_handle(),
                    signals.settings.as_raw_handle(),
                    signals.brightness.as_raw_handle(),
                ];
                loop {
                    // SAFETY: The fixed array and its owned handles outlive the wait.
                    let result = unsafe {
                        WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, INFINITE)
                    };
                    let open = match result.wrapping_sub(WAIT_OBJECT_0) {
                        1 => Open::Settings,
                        2 => Open::Brightness,
                        _ => break,
                    };
                    if sender.send(open).is_err() {
                        break;
                    }
                    ctx.request_repaint_of(egui::ViewportId::ROOT);
                }
            })?;
        Ok(Listener {
            events,
            stop,
            worker: Some(worker),
        })
    }
}

pub struct Listener {
    pub events: mpsc::Receiver<Open>,
    stop: Arc<OwnedHandle>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        if signal(&self.stop).is_ok()
            && let Some(worker) = self.worker.take()
        {
            let _ = worker.join();
        }
    }
}

fn event(name: Option<&[u16]>) -> io::Result<OwnedHandle> {
    // SAFETY: A named event has a live NUL-terminated string. Events are auto-reset.
    owned(unsafe {
        CreateEventW(
            ptr::null(),
            0,
            0,
            name.map_or(ptr::null(), |name| name.as_ptr()),
        )
    })
}

fn signal(event: &OwnedHandle) -> io::Result<()> {
    // SAFETY: The shared borrow keeps the owned event handle alive.
    if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: Creation returned a live handle and transfers its unique ownership.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::Path,
        process::{Child, Command, Stdio},
        time::{Duration, Instant},
    };

    #[test]
    #[ignore = "Child process entry point for the single-instance regression"]
    fn process_entry() {
        let name = std::env::var("MMB_INSTANCE_TEST_NAME").unwrap();
        let marker = std::env::var_os("MMB_INSTANCE_TEST_MARKER").unwrap();
        let open = match std::env::var("MMB_INSTANCE_TEST_OPEN").unwrap().as_str() {
            "brightness" => Some(Open::Brightness),
            "settings" => Some(Open::Settings),
            _ => None,
        };
        let Some(instance) = Instance::acquire_named(&name, open).unwrap() else {
            std::fs::write(marker, "secondary").unwrap();
            return;
        };
        std::fs::write(&marker, "primary").unwrap();
        // Deliberately attach after the secondary launches to verify a cold activation.
        thread::sleep(Duration::from_millis(300));
        let listener = instance.listen(egui::Context::default()).unwrap();
        if let Ok(open) = listener.events.recv_timeout(Duration::from_secs(8)) {
            std::fs::write(marker, format!("{open:?}")).unwrap();
        }
    }

    fn launch(name: &str, marker: &Path, open: &str) -> TestChild {
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "instance::tests::process_entry", "--ignored"])
            .env("MMB_INSTANCE_TEST_NAME", name)
            .env("MMB_INSTANCE_TEST_MARKER", marker)
            .env("MMB_INSTANCE_TEST_OPEN", open)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        TestChild(child)
    }

    struct TestChild(Child);

    impl TestChild {
        fn finish(&mut self) {
            let until = Instant::now() + Duration::from_secs(6);
            loop {
                if let Some(status) = self.0.try_wait().unwrap() {
                    assert!(status.success());
                    return;
                }
                assert!(Instant::now() < until, "instance did not exit");
                thread::sleep(Duration::from_millis(15));
            }
        }
    }

    impl Drop for TestChild {
        fn drop(&mut self) {
            if matches!(self.0.try_wait(), Ok(None)) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }

    fn wait_for_marker(marker: &Path, value: &str) {
        let until = Instant::now() + Duration::from_secs(6);
        while std::fs::read_to_string(marker).as_deref().ok() != Some(value) {
            assert!(Instant::now() < until, "missing {value} in {marker:?}");
            thread::sleep(Duration::from_millis(15));
        }
    }

    #[test]
    fn simultaneous_starts_forward_and_recover_after_exit() {
        let name = format!(
            "Local\\MultiMonitorBrightness.InstanceTest.{}",
            std::process::id()
        );
        let dir = std::path::PathBuf::from("target").join(name.rsplit('.').next().unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        let markers = [
            dir.join("first"),
            dir.join("second"),
            dir.join("silent"),
            dir.join("restart"),
        ];
        let mut first = launch(&name, &markers[0], "settings");
        let mut second = launch(&name, &markers[1], "settings");
        first.finish();
        second.finish();
        let results = [&markers[0], &markers[1]].map(|path| std::fs::read_to_string(path).unwrap());
        assert!(results.contains(&"Settings".into()) && results.contains(&"secondary".into()));

        let mut primary = launch(&name, &markers[3], "silent");
        wait_for_marker(&markers[3], "primary");
        launch(&name, &markers[2], "silent").finish();
        wait_for_marker(&markers[2], "secondary");
        assert!(primary.0.try_wait().unwrap().is_none());
        primary.0.kill().unwrap();
        primary.0.wait().unwrap();
        std::fs::remove_file(&markers[3]).unwrap();

        let mut fresh = launch(&name, &markers[3], "silent");
        wait_for_marker(&markers[3], "primary");
        launch(&name, &markers[2], "brightness").finish();
        fresh.finish();
        wait_for_marker(&markers[3], "Brightness");
        for marker in markers {
            std::fs::remove_file(marker).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
