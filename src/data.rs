use crate::sensors::{threads, NA};
use serde::Deserialize;
use std::collections::HashMap;
use wmi::{COMLibrary, Variant, WMIConnection};

type Row = HashMap<String, Variant>;
fn s(row: &Row, key: &str) -> String {
    use Variant::*;
    match row.get(key) {
        Some(String(v)) => v.trim().to_owned(),
        Some(UI1(v)) => v.to_string(),
        Some(UI2(v)) => v.to_string(),
        Some(UI4(v)) => v.to_string(),
        Some(UI8(v)) => v.to_string(),
        Some(I4(v)) => v.to_string(),
        Some(I2(v)) => v.to_string(),
        Some(I8(v)) => v.to_string(),
        _ => Default::default(),
    }
}
#[derive(Default, Debug)]
pub struct Inventory {
    pub cpu: String,
    pub gpu: String,
    pub cores: String,
    pub ram: String,
    pub modules: String,
    pub board: String,
    pub bios: String,
    pub monitor: String,
    pub os: String,
    pub driver: String,
    pub storage: String,
    pub health: String,
    pub firmware: String,
    pub bus: String,
}
impl Inventory {
    pub fn read(w: &WMIConnection, com: COMLibrary) -> Self {
        let mut h = Self::default();
        let first = |q: &str| {
            w.raw_query::<Row>(q)
                .unwrap_or_default()
                .into_iter()
                .next()
                .unwrap_or_default()
        };
        let p = first("SELECT Name,NumberOfCores,NumberOfLogicalProcessors FROM Win32_Processor");
        let n = s(&p, "NumberOfCores");
        h.cores = format!(
            "{} ядер   /   {} потоков",
            n,
            s(&p, "NumberOfLogicalProcessors")
        );
        h.cpu = s(&p, "Name")
            .replace(&format!(" {n}-Core Processor"), "")
            .replace("(R)", "")
            .replace("(TM)", "");
        let g=first("SELECT Name,DriverVersion,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate FROM Win32_VideoController WHERE CurrentHorizontalResolution > 0");
        h.gpu = s(&g, "Name");
        h.driver = s(&g, "DriverVersion");
        h.monitor = format!(
            "{} × {}   ·   {} Гц",
            s(&g, "CurrentHorizontalResolution"),
            s(&g, "CurrentVerticalResolution"),
            s(&g, "CurrentRefreshRate")
        );
        let b = first("SELECT Manufacturer,Product FROM Win32_BaseBoard");
        h.board = format!(
            "{} {}",
            s(&b, "Manufacturer").replace(" Technology Co., Ltd.", ""),
            s(&b, "Product")
        );
        h.bios = s(
            &first("SELECT SMBIOSBIOSVersion FROM Win32_BIOS"),
            "SMBIOSBIOSVersion",
        );
        let os = first("SELECT Caption,BuildNumber FROM Win32_OperatingSystem");
        h.os = format!(
            "{}  ·  {}",
            s(&os, "Caption")
                .replace("Майкрософт ", "")
                .replace("Microsoft ", ""),
            s(&os, "BuildNumber")
        );
        let mem=w.raw_query::<Row>("SELECT Capacity,PartNumber,ConfiguredClockSpeed,SMBIOSMemoryType FROM Win32_PhysicalMemory").unwrap_or_default();
        if let Some(m) = mem.first() {
            let ty = match s(m, "SMBIOSMemoryType").as_str() {
                "26" => "DDR4",
                "34" => "DDR5",
                "24" => "DDR3",
                _ => "ОЗУ",
            };
            h.ram = format!("{}  ·  {} МТ/с", ty, s(m, "ConfiguredClockSpeed"));
            if mem.iter().all(|v| {
                s(v, "Capacity") == s(m, "Capacity") && s(v, "PartNumber") == s(m, "PartNumber")
            }) {
                h.modules = format!(
                    "{} × {} ГБ  ·  {}",
                    mem.len(),
                    s(m, "Capacity").parse::<u64>().unwrap_or_default() >> 30,
                    s(m, "PartNumber")
                );
            } else {
                h.modules = mem
                    .iter()
                    .map(|m| s(m, "PartNumber"))
                    .collect::<Vec<_>>()
                    .join(", ");
            }
        }
        if let Ok(storage) =
            WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage", com)
        {
            let disks=storage.raw_query::<Row>("SELECT FriendlyName,HealthStatus,BusType,MediaType,FirmwareVersion FROM MSFT_PhysicalDisk").unwrap_or_default();
            h.storage = disks
                .iter()
                .map(|d| s(d, "FriendlyName"))
                .collect::<Vec<_>>()
                .join(", ");
            h.health = disks
                .iter()
                .map(|d| match s(d, "HealthStatus").as_str() {
                    "0" => "Исправен",
                    "1" => "Предупреждение",
                    "2" => "Ошибка",
                    _ => "Нет данных",
                })
                .collect::<Vec<_>>()
                .join(", ");
            if disks.len() == 1 {
                let d = &disks[0];
                h.firmware = s(d, "FirmwareVersion");
                h.bus = format!(
                    "{} {}",
                    match s(d, "BusType").as_str() {
                        "17" => "NVMe",
                        "11" => "SATA",
                        "7" => "USB",
                        _ => "",
                    },
                    match s(d, "MediaType").as_str() {
                        "4" => "SSD",
                        "3" => "HDD",
                        _ => "",
                    }
                );
            }
        }
        h
    }
}
#[derive(Deserialize, Debug)]
#[allow(non_snake_case)]
struct Raw {
    IDProcess: u32,
    Name: String,
    PercentProcessorTime: u64,
    Timestamp_Sys100NS: u64,
    WorkingSetPrivate: u64,
    ElapsedTime: u64,
}
#[derive(Clone, Debug)]
pub struct Proc {
    pub name: String,
    pub pid: u32,
    pub ram: f64,
    pub cpu: f64,
    pub count: usize,
}
#[derive(Default)]
pub struct ProcReader {
    prev: HashMap<u32, Raw>,
}
impl ProcReader {
    pub fn read(&mut self, w: &WMIConnection) -> Result<Vec<Proc>, String> {
        let rows=w.raw_query::<Raw>("SELECT IDProcess,Name,PercentProcessorTime,Timestamp_Sys100NS,WorkingSetPrivate,ElapsedTime FROM Win32_PerfRawData_PerfProc_Process").map_err(|e|e.to_string())?;
        let mut list = Vec::with_capacity(rows.len());
        let mut next = HashMap::new();
        let threads = threads() as f64;
        for r in rows {
            let pid = r.IDProcess;
            if pid == 0 {
                continue;
            }
            let mut cpu = NA;
            if let Some(last) = self.prev.get(&pid) {
                if r.ElapsedTime == last.ElapsedTime
                    && r.Timestamp_Sys100NS > last.Timestamp_Sys100NS
                    && r.PercentProcessorTime >= last.PercentProcessorTime
                {
                    cpu = (100. * (r.PercentProcessorTime - last.PercentProcessorTime) as f64
                        / (r.Timestamp_Sys100NS - last.Timestamp_Sys100NS) as f64
                        / threads)
                        .min(100.);
                }
            }
            list.push(Proc {
                name: r.Name.split('#').next().unwrap_or_default().to_owned(),
                pid,
                ram: r.WorkingSetPrivate as f64,
                count: 1,
                cpu,
            });
            next.insert(pid, r);
        }
        self.prev = next;
        Ok(list)
    }
}
pub fn grouped(rows: &[Proc]) -> Vec<Proc> {
    let mut map = HashMap::<&str, Proc>::new();
    for p in rows {
        map.entry(p.name.as_str())
            .and_modify(|g| {
                g.ram += p.ram;
                g.count += 1;
                g.pid = 0;
                if p.cpu.is_finite() {
                    g.cpu = if g.cpu.is_nan() { p.cpu } else { g.cpu + p.cpu };
                }
            })
            .or_insert_with(|| p.clone());
    }
    let mut list: Vec<_> = map.into_values().collect();
    list.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.ram.total_cmp(&a.ram)));
    list.sort_by_key(|p| p.cpu.is_nan());
    list
}
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Service {
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub state: String,
    pub start_mode: String,
    pub accept_stop: bool,
    pub process_id: u32,
    #[serde(rename = "PathName")]
    pub path: Option<String>,
}
impl Service {
    pub fn read(w: &WMIConnection) -> Result<Vec<Self>, String> {
        let mut list=w.raw_query::<Self>("SELECT Name,DisplayName,Description,State,StartMode,ProcessId,AcceptStop,PathName FROM Win32_Service").map_err(|e|e.to_string())?;
        list.sort_by_cached_key(|s| s.display().to_lowercase());
        Ok(list)
    }
    pub fn display(&self) -> &str {
        match self.name.as_str() {
            "PolynomMdmApiSvc" => "ПОЛИНОМ · КОМПАС-3D",
            "SotaConnectDaemon" => "SotaVPN",
            "RepetierServer" => "Repetier Server",
            _ => &self.display_name,
        }
    }
    pub fn desc(&self) -> &str {
        match self.name.as_str() {
            "PolynomMdmApiSvc" => {
                "Сервер ПОЛИНОМ для КОМПАС-3D. Перед остановкой сохраните работу и закройте КОМПАС."
            }
            "SotaConnectDaemon" => {
                "Служба соединения SotaVPN. Остановка прервёт соединение через VPN."
            }
            "PostgreSQL" => "Сервер базы данных. Остановка прервёт работу подключённых приложений.",
            "RepetierServer" => "Сервер 3D-печати. Во время печати оставьте службу включённой.",
            "Parsec" => "Служба удалённого доступа. При остановке может прерваться текущий сеанс.",
            _ => self
                .description
                .as_deref()
                .unwrap_or("Описание службы отсутствует."),
        }
    }
    pub fn running(&self) -> bool {
        self.state == "Running"
    }
    pub fn state_ru(&self) -> &str {
        match self.state.as_str() {
            "Running" => "Работает",
            "Stopped" => "Остановлена",
            "Paused" => "Приостановлена",
            "Start Pending" => "Запускается",
            "Stop Pending" => "Останавливается",
            _ => "Переход",
        }
    }
    pub fn mode(&self) -> &str {
        match self.start_mode.as_str() {
            "Auto" => "Автоматически",
            "Manual" => "Вручную",
            "Disabled" => "Отключена",
            _ => "—",
        }
    }
    pub fn exe(&self) -> &str {
        let path = self.path.as_deref().unwrap_or("").trim_start_matches('"');
        path.to_ascii_lowercase()
            .find(".exe")
            .map(|i| &path[..i + 4])
            .unwrap_or("")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aggregate() {
        let a = Proc {
            name: "x".into(),
            pid: 1,
            ram: 2.,
            cpu: 2.5,
            count: 1,
        };
        let mut b = a.clone();
        b.pid = 3;
        b.cpu = NA;
        let g = grouped(&[a, b]);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].count, g[0].ram, g[0].cpu, g[0].pid), (2, 4., 2.5, 0));
    }
}
