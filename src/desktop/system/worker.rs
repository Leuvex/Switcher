use std::{
    cell::RefCell,
    io::{self, Read, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    process::{Child, Command, Stdio},
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{Pipes::PeekNamedPipe, Threading::CREATE_NO_WINDOW},
};

const LIMIT: usize = 2048;
const TIMEOUT: Duration = Duration::from_millis(400);

struct Worker {
    target: (u32, usize),
    job: Child,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.job.kill();
        let _ = self.job.wait();
    }
}

impl Worker {
    fn start(command: &mut Command, target: (u32, usize)) -> io::Result<Self> {
        let job = command
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self { target, job })
    }

    fn request(&mut self, timeout: Duration, all_apps: bool) -> Option<Vec<u8>> {
        let start = Instant::now();
        self.job
            .stdin
            .as_mut()?
            .write_all(&[if all_apps { 2 } else { 1 }])
            .ok()?;
        let pipe = self.job.stdout.as_mut()?;
        let mut bytes = Vec::new();
        // Only one outstanding request. Never block on a partial reply from a hung UIA provider.
        while start.elapsed() < timeout {
            let mut available = 0;
            if unsafe {
                PeekNamedPipe(
                    pipe.as_raw_handle(),
                    null_mut(),
                    0,
                    null_mut(),
                    &mut available,
                    null_mut(),
                )
            } == 0
            {
                return None;
            }
            if available == 0 {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            let offset = bytes.len();
            let end = offset + available as usize;
            if end > LIMIT + 2 {
                return None;
            }
            bytes.resize(end, 0);
            pipe.read_exact(&mut bytes[offset..]).ok()?;
            if end >= 2 {
                let len = usize::from(u16::from_le_bytes([bytes[0], bytes[1]]));
                if len > LIMIT || end > len + 2 {
                    return None;
                }
                if end == len + 2 {
                    return Some(bytes.split_off(2));
                }
            }
        }
        None
    }
}

#[derive(Default)]
pub(super) struct Client(RefCell<Option<Worker>>);

impl Client {
    fn command(pid: u32, hwnd: HWND, arg: &str, key: &str) -> Option<Command> {
        let mut command = Command::new(std::env::current_exe().ok()?);
        command
            .arg(arg)
            .env_remove("SWITCHER_EXPECTED_EDIT")
            .env_remove("SWITCHER_CARET")
            .env(key, format!("{pid}:{}", hwnd as usize));
        Some(command)
    }

    pub(super) fn prepare(&self, pid: u32, hwnd: HWND) -> Option<()> {
        let target = (pid, hwnd as usize);
        let mut slot = self.0.try_borrow_mut().ok()?;
        if slot.as_ref().is_none_or(|w| w.target != target) {
            let mut command = Self::command(pid, hwnd, "--caret-child", "SWITCHER_CARET")?;
            slot.take();
            *slot = Some(Worker::start(&mut command, target).ok()?);
        }
        Some(())
    }

    pub(super) fn probe(
        &self,
        pid: u32,
        hwnd: HWND,
        arg: &str,
        key: &str,
        all_apps: bool,
    ) -> Option<Vec<u8>> {
        self.exchange(
            &mut Self::command(pid, hwnd, arg, key)?,
            (pid, hwnd as usize),
            TIMEOUT,
            all_apps,
        )
    }
    fn exchange(
        &self,
        command: &mut Command,
        target: (u32, usize),
        timeout: Duration,
        all_apps: bool,
    ) -> Option<Vec<u8>> {
        let mut slot = self.0.try_borrow_mut().ok()?;
        if slot.as_ref().is_none_or(|w| w.target != target) {
            slot.take();
            *slot = Some(Worker::start(command, target).ok()?);
        }
        let reply = slot.as_mut()?.request(timeout, all_apps);
        if reply.is_none() {
            slot.take();
        }
        reply
    }
}

pub(super) fn serve(mut inspect: impl FnMut(bool) -> Option<Vec<u8>>) -> i32 {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut request = [0];
    while input.read_exact(&mut request).is_ok() {
        // The same worker can serve requests before and after the preference changes.
        let all_apps = match request[0] {
            1 => false,
            2 => true,
            _ => return 1,
        };
        let reply = inspect(all_apps).unwrap_or_default();
        if reply.len() > LIMIT
            || output
                .write_all(&(reply.len() as u16).to_le_bytes())
                .is_err()
            || output.write_all(&reply).is_err()
            || output.flush().is_err()
        {
            return 1;
        }
    }
    0
}
