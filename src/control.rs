use crate::{data::Service, sensors::wide};
use std::{
    path::Path,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{Services::*, Threading::*},
        UI::Shell::*,
    },
};
use wmi::{COMLibrary, WMIConnection};

pub const DEFAULT_PINS: [&str; 4] = [
    "PolynomMdmApiSvc",
    "SotaConnectDaemon",
    "PostgreSQL",
    "RepetierServer",
];
pub fn pins_path() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("favorites.txt")
}

fn executable(name: &str) -> Option<&'static str> {
    Some(match name {
        "PolynomMdmApiSvc" => "PolynomAppServer.exe",
        "PostgreSQL" => "pg_ctl.exe",
        "RepetierServer" => "RepetierServer.exe",
        "SotaConnectDaemon" => "kittend.exe",
        "Parsec" => "pservice.exe",
        "Steam Client Service" => "steamservice.exe",
        "DiscordSystemHelper" => "DiscordSystemHelper.exe",
        "XboxService" => "XboxService.exe",
        "ClickToRunSvc" => "OfficeClickToRun.exe",
        "NvContainerLocalSystem" => "nvcontainer.exe",
        _ => return None,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Start,
    Stop,
    Restart,
    Manual,
    Auto,
}
impl Op {
    pub fn label(self) -> &'static str {
        match self {
            Self::Start => "Запустить",
            Self::Stop => "Остановить",
            Self::Restart => "Перезапустить",
            Self::Auto => "Включить автозапуск",
            Self::Manual => "Перевести на ручной запуск",
        }
    }
    pub fn arg(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
            Self::Manual => "manual",
            Self::Auto => "auto",
        }
    }
    pub fn parse(arg: &str) -> Option<Self> {
        [
            Self::Start,
            Self::Stop,
            Self::Restart,
            Self::Manual,
            Self::Auto,
        ]
        .into_iter()
        .find(|op| op.arg() == arg)
    }
    pub fn warn(self) -> &'static str {
        match self {
Self::Manual => "При следующей загрузке Windows служба будет запускаться по запросу. Её текущее состояние не изменится.",
Self::Auto => "При следующей загрузке Windows служба запустится автоматически. Текущее состояние не изменится.",
Self::Start => "Служба запустится сейчас. Тип запуска не изменится.",
Self::Stop|Self::Restart => "Остановка может прервать работу связанных приложений. Сохраните изменения перед продолжением.",
}
    }
}
impl Service {
    pub fn managed(&self) -> bool {
        executable(&self.name).is_some_and(|expected| {
            Path::new(self.exe())
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(expected))
        })
    }
    pub fn permits(&self, op: Op) -> bool {
        if !self.managed() || !matches!(self.state.as_str(), "Stopped" | "Running") {
            return false;
        }
        match op {
            Op::Start => !self.running() && self.start_mode != "Disabled",
            Op::Stop => self.running() && self.accept_stop,
            Op::Restart => self.running() && self.accept_stop && self.start_mode != "Disabled",
            Op::Auto => self.start_mode == "Manual",
            Op::Manual => self.start_mode == "Auto",
        }
    }
}
struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
fn wait(h: SC_HANDLE, target: u32) -> Result<(), i32> {
    let deadline = Instant::now() + Duration::from_secs(24);
    loop {
        let mut status = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(h, &mut status) } == 0 {
            return Err(4);
        }
        if status.dwCurrentState == target {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(5);
        }
        if target == SERVICE_RUNNING && status.dwCurrentState == SERVICE_STOPPED {
            return Err(4);
        }
        thread::sleep(Duration::from_millis(250));
    }
}
// The elevated branch accepts only a fixed operation and a local, verified application service.
// It never accepts a path or a command line to run and never stops dependent services.
pub fn execute(name: &str, arg: &str) -> Result<(), i32> {
    let op = Op::parse(arg).ok_or(2)?;
    executable(name).ok_or(2)?;
    let w = WMIConnection::new(COMLibrary::new().map_err(|_| 4)?).map_err(|_| 4)?;
    let svc = Service::read(&w)
        .map_err(|_| 4)?
        .into_iter()
        .find(|s| s.name == name)
        .ok_or(2)?;
    if !svc.permits(op) {
        return Err(2);
    }
    let access = match op {
        Op::Start => SERVICE_START,
        Op::Stop => SERVICE_STOP,
        Op::Restart => SERVICE_START | SERVICE_STOP,
        _ => SERVICE_CHANGE_CONFIG,
    };
    unsafe {
        let manager = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if manager.is_null() {
            return Err(4);
        }
        let manager = Handle(manager);
        let handle = OpenServiceW(
            manager.0,
            wide(name).as_ptr(),
            access | SERVICE_QUERY_STATUS,
        );
        if handle.is_null() {
            return Err(4);
        }
        let h = Handle(handle);
        if matches!(op, Op::Manual | Op::Auto) {
            let mode = if op == Op::Auto {
                SERVICE_AUTO_START
            } else {
                SERVICE_DEMAND_START
            };
            if ChangeServiceConfigW(
                h.0,
                SERVICE_NO_CHANGE,
                mode,
                SERVICE_NO_CHANGE,
                null(),
                null(),
                null_mut(),
                null(),
                null(),
                null(),
                null(),
            ) == 0
            {
                return Err(4);
            }
            return Ok(());
        }
        if op != Op::Start {
            let mut status = SERVICE_STATUS::default();
            if ControlService(h.0, SERVICE_CONTROL_STOP, &mut status) == 0 {
                return Err(if GetLastError() == ERROR_DEPENDENT_SERVICES_RUNNING {
                    3
                } else {
                    4
                });
            }
            wait(h.0, SERVICE_STOPPED)?;
        }
        if op != Op::Stop {
            if StartServiceW(h.0, 0, null()) == 0 {
                return Err(4);
            }
            wait(h.0, SERVICE_RUNNING)?;
        }
    }
    Ok(())
}
pub fn request(s: &Service, op: Op) -> String {
    if !s.permits(op) {
        return "Действие недоступно.".into();
    }
    let Ok(path) = std::env::current_exe() else {
        return "Не удалось определить путь к Pulse.".into();
    };
    use std::os::windows::ffi::OsStrExt;
    let file: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let args = wide(&format!("--service \"{}\" {}", s.name, op.arg()));
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        nShow: 0,
        ..Default::default()
    };
    let result = unsafe {
        if ShellExecuteExW(&mut launch) == 0 {
            if GetLastError() == ERROR_CANCELLED {
                6
            } else {
                4
            }
        } else if launch.hProcess.is_null() {
            4
        } else {
            let mut code = 4;
            if WaitForSingleObject(launch.hProcess, 65000) == WAIT_OBJECT_0 {
                GetExitCodeProcess(launch.hProcess, &mut code);
            } else {
                code = 5
            }
            CloseHandle(launch.hProcess);
            code
        }
    };
    match result {
        0 => "Команда выполнена.",
        2 => "Состояние изменилось. Обновите список.",
        3 => "Остановка отменена. Работают зависимые службы.",
        5 => "Время ожидания истекло. Проверьте состояние службы.",
        6 => "Запрос отменён.",
        _ => "Windows не выполнила команду. Проверьте службу.",
    }
    .into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_unknown_actions() {
        assert!(executable("WinDefend").is_none());
        assert!(Op::parse("other").is_none());
    }
    #[test]
    fn check_status_and_path() {
        let mut s = Service {
            name: "PolynomMdmApiSvc".into(),
            path: Some(r"D:\test\PolynomAppServer.exe".into()),
            start_mode: "Auto".into(),
            state: "Running".into(),
            accept_stop: true,
            ..Default::default()
        };
        assert!(s.permits(Op::Stop) && s.permits(Op::Restart) && s.permits(Op::Manual));
        assert!(!s.permits(Op::Start));
        s.accept_stop = false;
        assert!(!s.permits(Op::Stop));
        s.state = "Stopped".into();
        assert!(s.permits(Op::Start));
        s.start_mode = "Disabled".into();
        assert!(!s.permits(Op::Start));
        s.path = Some("unknown.exe".into());
        assert!(!s.managed());
    }
}
