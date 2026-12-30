//! Samples process resident memory away from the render thread.
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Copy)]
pub(crate) struct QpcAnchor {
    pub(crate) counter: u64,
    pub(crate) bracket: u64,
    pub(crate) frequency: u64,
    pub(crate) unix_ns: u64,
}

#[derive(Clone, Default)]
pub struct Resident {
    bytes: Arc<AtomicU64>,
    qpc: Arc<std::sync::Mutex<Option<QpcAnchor>>>,
}

impl Resident {
    pub fn bytes(&self) -> Option<u64> {
        let value = self.bytes.load(Ordering::Relaxed);
        (value != 0).then_some(value)
    }

    pub(crate) fn qpc(&self) -> Option<QpcAnchor> {
        *self.qpc.lock().ok()?
    }

    fn update(&self, bytes: Option<u64>) {
        self.bytes.store(bytes.unwrap_or(0), Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Sampler {
    resident: Resident,
    #[cfg(target_os = "linux")]
    stop: Option<std::sync::mpsc::Sender<()>>,
    #[cfg(windows)]
    child: Option<std::process::Child>,
}

impl Sampler {
    pub fn start() -> Self {
        let mut sampler = Self::default();
        sampler.run();
        sampler
    }

    pub fn resident(&self) -> Resident {
        self.resident.clone()
    }

    #[cfg(target_os = "linux")]
    fn run(&mut self) {
        use std::{sync::mpsc, time::Duration};
        let (stop, listen) = mpsc::channel();
        let resident = self.resident.clone();
        let task = std::thread::Builder::new()
            .name("mercatia-memory".into())
            .spawn(move || {
                loop {
                    let bytes = std::fs::read_to_string("/proc/self/status")
                        .ok()
                        .and_then(|status| linux_rss(&status));
                    resident.update(bytes);
                    if listen.recv_timeout(Duration::from_millis(500))
                        != Err(mpsc::RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
            });
        if task.is_ok() {
            self.stop = Some(stop);
        }
    }

    #[cfg(windows)]
    fn run(&mut self) {
        use std::{
            io::{BufRead, BufReader},
            os::windows::process::CommandExt,
            process::{Command, Stdio},
        };
        let pid = std::process::id();
        let command = format!(
            "$mercatiaProcess = [Diagnostics.Process]::GetProcessById({pid}); \
             while (-not $mercatiaProcess.HasExited) {{ $mercatiaProcess.Refresh(); \
             $mercatiaBefore = [Diagnostics.Stopwatch]::GetTimestamp(); \
             $mercatiaUtc = ([DateTime]::UtcNow.Ticks - 621355968000000000L) * 100L; \
             $mercatiaAfter = [Diagnostics.Stopwatch]::GetTimestamp(); \
             [Console]::WriteLine(('{{0}} {{1}} {{2}} {{3}} {{4}}' -f $mercatiaProcess.WorkingSet64, \
             $mercatiaBefore, $mercatiaAfter, [Diagnostics.Stopwatch]::Frequency, $mercatiaUtc)); \
             Start-Sleep -Milliseconds 500 }}"
        );
        let Ok(mut child) = Command::new("powershell.exe")
            .creation_flags(0x0800_0000)
            .args(["-NoProfile", "-NonInteractive", "-Command", &command])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };
        let resident = self.resident.clone();
        let task = std::thread::Builder::new()
            .name("mercatia-memory".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let mut values = line.split_whitespace().map(|value| value.parse::<u64>());
                    resident.update(values.next().and_then(Result::ok));
                    if let [
                        Some(Ok(before)),
                        Some(Ok(after)),
                        Some(Ok(frequency)),
                        Some(Ok(unix_ns)),
                    ] = [values.next(), values.next(), values.next(), values.next()]
                        && let Some(bracket) = after.checked_sub(before)
                        && let Ok(mut anchor) = resident.qpc.lock()
                    {
                        *anchor = Some(QpcAnchor {
                            counter: before + bracket / 2,
                            bracket,
                            frequency,
                            unix_ns,
                        });
                    }
                }
                resident.update(None);
            });
        if task.is_ok() {
            self.child = Some(child);
        } else {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn run(&mut self) {
        self.resident.update(None);
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        #[cfg(windows)]
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(any(test, target_os = "linux"))]
fn linux_rss(status: &str) -> Option<u64> {
    let mut fields = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .split_whitespace();
    let kib = fields.next()?.parse::<u64>().ok()?;
    (fields.next()? == "kB")
        .then(|| kib.checked_mul(1024))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_rss_uses_only_the_resident_field() {
        assert_eq!(linux_rss("VmSize: 912 kB\nVmRSS: 21 kB\n"), Some(21 * 1024));
        assert_eq!(linux_rss("VmSize: 912 kB\n"), None);
        assert_eq!(linux_rss("VmRSS: 5 MB\n"), None);
    }
}
