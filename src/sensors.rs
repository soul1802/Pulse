use std::{
    collections::HashMap,
    mem::{size_of, transmute},
    ptr::{null, null_mut},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{CloseHandle, FreeLibrary, FILETIME, HMODULE},
        NetworkManagement::IpHelper::*,
        Storage::FileSystem::*,
        System::{
            LibraryLoader::*, Memory::*, Performance::*, ProcessStatus::*, SystemInformation::*,
            Threading::GetSystemTimes,
        },
    },
};
pub const GB: f64 = 1073741824.;
pub const MB: f64 = 1048576.;
pub const NA: f64 = f64::NAN;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn string(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
}
#[derive(Clone, Debug)]
pub struct Volume {
    pub letter: String,
    pub free: f64,
    pub total: f64,
}
fn volumes() -> Vec<Volume> {
    let mut list = vec![];
    unsafe {
        let mask = GetLogicalDrives();
        for n in 0..26 {
            if mask & (1 << n) == 0 {
                continue;
            }
            let name = format!("{}:", (b'A' + n) as char);
            let root = wide(&format!("{}\\", name));
            if GetDriveTypeW(root.as_ptr()) != 3 {
                continue;
            }
            let (mut free, mut total) = (0, 0);
            if GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, null_mut()) != 0
                && total > 0
            {
                list.push(Volume {
                    letter: name,
                    total: total as f64,
                    free: free as f64,
                })
            }
        }
    }
    list
}
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub name: String,
    pub model: String,
    pub speed: u64,
}
macro_rules! readings{
    ($($field:ident),*)=>{
        #[derive(Clone,Debug)]
        pub struct Frame{pub time:Instant,pub stamp:String,pub up:u64,pub volumes:Vec<Volume>,pub net:Network,
            pub cores:Vec<f64>,pub mahm:bool,pub nvml:bool,$(pub $field:f64),* }
        impl Default for Frame{
            fn default()->Self{Self{time:Instant::now(),stamp:String::new(),up:0,volumes:vec![],net:Network::default(),cores:vec![],mahm:false,nvml:false,$($field:NA),*}}
        }
    }
}
readings!(
    cpu, temp, clock, power, gpu, gtemp, gclock, gpower, fan, fan2, fanpct, vused, vtotal, mclock,
    used, total, commit, limit, cache, busy, read, write, iops, latency, rx, tx
);
impl Frame {
    pub fn ram(&self) -> f64 {
        100. * self.used / self.total
    }
}
pub fn threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}
struct Counters {
    query: PDH_HQUERY,
    handles: Vec<PDH_HCOUNTER>,
}
impl Counters {
    fn new() -> Self {
        unsafe {
            let mut query = null_mut();
            let mut handles = vec![];
            if PdhOpenQueryW(null(), 0, &mut query) == 0 {
                let paths = [
                    "Disk Read Bytes/sec",
                    "Disk Write Bytes/sec",
                    "% Idle Time",
                    "Disk Transfers/sec",
                    "Avg. Disk sec/Transfer",
                ]
                .into_iter()
                .map(|v| format!(r"\PhysicalDisk(_Total)\{v}"))
                .chain((0..threads()).map(|i| format!(r"\Processor({i})\% Processor Time")));
                for path in paths {
                    let mut h = null_mut();
                    let rc = PdhAddEnglishCounterW(query, wide(&path).as_ptr(), 0, &mut h);
                    handles.push(if rc == 0 { h } else { null_mut() });
                }
            }
            Self { query, handles }
        }
    }
    fn read(&self, f: &mut Frame) {
        unsafe {
            if self.query.is_null() || PdhCollectQueryData(self.query) != 0 {
                return;
            }
            let get = |idx: usize| {
                let h = self.handles[idx];
                let mut value = PDH_FMT_COUNTERVALUE::default();
                if !h.is_null()
                    && PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, null_mut(), &mut value) == 0
                    && value.CStatus <= 1
                {
                    value.Anonymous.doubleValue
                } else {
                    NA
                }
            };
            f.read = get(0);
            f.write = get(1);
            f.busy = (100. - get(2)).clamp(0., 100.);
            f.iops = get(3);
            f.latency = get(4) * 1000.;
            f.cores = (5..self.handles.len()).map(get).collect();
        }
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        if !self.query.is_null() {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}

// MSI Afterburner SDK v2. Each record is guarded by the mapped length and polling timestamp.
fn decode_mahm(data: &[u8], now: u64, f: &mut Frame) {
    if data.len() < 32 {
        return;
    }
    let u = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
    if u(0) != 0x4d41484d || u(4) != 0x20000 || now.abs_diff(u(20) as u64) > 12 {
        return;
    }
    let (base, n, size) = (u(8) as usize, u(12) as usize, u(16) as usize);
    if base < 32 || size < 1324 || n > 4096 || base + n * size > data.len() {
        return;
    }
    for i in 0..n {
        let off = base + i * size;
        let value = f32::from_bits(u(off + 1300)) as f64;
        if !(-50.0..=1_000_000.).contains(&value) {
            continue;
        }
        let id = u(off + 1320);
        let name = data[off..off + 260]
            .split(|c| *c == 0)
            .next()
            .unwrap_or_default();
        match (id, name) {
            (128, b"CPU temperature") => f.temp = value,
            (160, b"CPU clock") => f.clock = value,
            (256, b"CPU power") => f.power = value,
            _ if u(off + 1316) == 0 => match id {
                0 => f.gtemp = value,
                48 => f.gpu = value,
                32 => f.gclock = value,
                49 => f.vused = value * MB,
                97 => f.gpower = value,
                34 => f.mclock = value,
                16 => f.fanpct = value,
                17 => f.fan = value,
                19 => f.fan2 = value,
                _ => {}
            },
            _ => {}
        }
    }
    f.mahm = true;
}
fn afterburner(f: &mut Frame) {
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ, 0, w!("MAHMSharedMemory"));
        if h.is_null() {
            return;
        }
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(h);
        if view.Value.is_null() {
            return;
        }
        let mut info = MEMORY_BASIC_INFORMATION::default();
        if VirtualQuery(view.Value, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) > 0 {
            let len = info.RegionSize.min(8 << 20);
            let mut snapshot = vec![0u8; len];
            std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), snapshot.as_mut_ptr(), len);
            decode_mahm(
                &snapshot,
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
                f,
            );
        }
        UnmapViewOfFile(view);
    }
}
// Load only the copy shipped with the display driver in System32.
type Device = *mut std::ffi::c_void;
struct Nv {
    lib: HMODULE,
    dev: Device,
    init: bool,
}
impl Nv {
    fn new() -> Self {
        unsafe {
            let lib = LoadLibraryExW(w!("nvml.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            let mut nv = Self {
                lib,
                dev: null_mut(),
                init: false,
            };
            if !lib.is_null() {
                if let (Some(a), Some(b)) = (
                    GetProcAddress(lib, c"nvmlInit_v2".as_ptr().cast()),
                    GetProcAddress(lib, c"nvmlDeviceGetHandleByIndex_v2".as_ptr().cast()),
                ) {
                    let init: unsafe extern "C" fn() -> i32 = transmute(a);
                    let handle: unsafe extern "C" fn(u32, *mut Device) -> i32 = transmute(b);
                    nv.init = init() == 0;
                    if nv.init && handle(0, &mut nv.dev) != 0 {
                        nv.dev = null_mut();
                    }
                }
            }
            nv
        }
    }
    fn read(&self, f: &mut Frame) {
        unsafe {
            if self.dev.is_null() {
                return;
            }
            let sample = |key: &[u8], arg: Option<u32>, ptr: *mut std::ffi::c_void| {
                let Some(p) = GetProcAddress(self.lib, key.as_ptr()) else {
                    return false;
                };
                if let Some(n) = arg {
                    let fun: unsafe extern "C" fn(Device, u32, *mut std::ffi::c_void) -> i32 =
                        transmute(p);
                    fun(self.dev, n, ptr) == 0
                } else {
                    let fun: unsafe extern "C" fn(Device, *mut std::ffi::c_void) -> i32 =
                        transmute(p);
                    fun(self.dev, ptr) == 0
                }
            };
            let mut m = [0u64; 3];
            let mut load = [0u32; 2];
            if sample(b"nvmlDeviceGetMemoryInfo\0", None, m.as_mut_ptr().cast()) {
                f.vtotal = m[0] as f64;
                f.vused = m[2] as f64;
                f.nvml = true;
            }
            if sample(
                b"nvmlDeviceGetUtilizationRates\0",
                None,
                load.as_mut_ptr().cast(),
            ) {
                f.gpu = load[0] as f64
            }
            let val = |key: &[u8], arg: Option<u32>, v: &mut f64, d: f64| {
                let mut n: u32 = 0;
                if sample(key, arg, (&mut n as *mut u32).cast()) {
                    *v = n as f64 / d;
                }
            };
            val(b"nvmlDeviceGetTemperature\0", Some(0), &mut f.gtemp, 1.);
            val(b"nvmlDeviceGetPowerUsage\0", None, &mut f.gpower, 1000.);
            val(b"nvmlDeviceGetClockInfo\0", Some(0), &mut f.gclock, 1.);
            val(b"nvmlDeviceGetClockInfo\0", Some(2), &mut f.mclock, 1.);
            if f.fanpct.is_nan() {
                val(b"nvmlDeviceGetFanSpeed\0", None, &mut f.fanpct, 1.)
            }
        }
    }
}
impl Drop for Nv {
    fn drop(&mut self) {
        unsafe {
            if self.lib.is_null() {
                return;
            }
            if self.init {
                if let Some(p) = GetProcAddress(self.lib, c"nvmlShutdown".as_ptr().cast()) {
                    let shutdown: unsafe extern "C" fn() -> i32 = transmute(p);
                    shutdown();
                }
            }
            FreeLibrary(self.lib);
        }
    }
}
type NetStats = HashMap<u32, (u64, u64, Instant)>;
fn network(prev: &mut NetStats, f: &mut Frame) {
    unsafe {
        let mut tbl = null_mut();
        if GetIfTable2(&mut tbl) != 0 || tbl.is_null() {
            return;
        }
        let rows = std::slice::from_raw_parts(
            std::ptr::addr_of!((*tbl).Table).cast::<MIB_IF_ROW2>(),
            (*tbl).NumEntries as usize,
        );
        let mut next = HashMap::new();
        let mut names = vec![];
        let mut desc = vec![];
        let (mut rx, mut tx, mut valid) = (0., 0., false);
        for r in rows {
            if r.OperStatus != 1
                || !matches!(r.Type, 6 | 71)
                || r.InterfaceAndOperStatusFlags._bitfield & 1 == 0
            {
                continue;
            }
            let id = r.InterfaceIndex;
            if let Some(&(r0, t0, when)) = prev.get(&id) {
                let dt = f.time.duration_since(when).as_secs_f64();
                if dt > 0. && r.InOctets >= r0 && r.OutOctets >= t0 {
                    rx += (r.InOctets - r0) as f64 / dt;
                    tx += (r.OutOctets - t0) as f64 / dt;
                    valid = true;
                }
            }
            next.insert(id, (r.InOctets, r.OutOctets, f.time));
            names.push(string(&r.Alias));
            desc.push(string(&r.Description));
            f.net.speed = f.net.speed.max(r.ReceiveLinkSpeed);
        }
        FreeMibTable(tbl.cast());
        *prev = next;
        f.net.name = names.join(" + ");
        f.net.model = desc.join(" · ");
        if valid {
            f.rx = rx;
            f.tx = tx
        }
    }
}
pub struct Sampler {
    prev: Option<(u64, u64)>,
    net: NetStats,
    counters: Counters,
    nv: Nv,
}
impl Sampler {
    pub fn new() -> Self {
        Self {
            prev: None,
            net: HashMap::new(),
            counters: Counters::new(),
            nv: Nv::new(),
        }
    }
    pub fn sample(&mut self) -> Frame {
        let mut f = Frame::default();
        unsafe {
            let mut local = Default::default();
            GetLocalTime(&mut local);
            f.stamp = format!(
                "{:02}:{:02}:{:02}",
                local.wHour, local.wMinute, local.wSecond
            );
            f.up = GetTickCount64() / 1000;
            let (mut idle, mut k, mut u) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            if GetSystemTimes(&mut idle, &mut k, &mut u) != 0 {
                let from = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
                let (t, i) = (from(k) + from(u), from(idle));
                if let Some((t0, i0)) = self.prev {
                    if t > t0 && i >= i0 {
                        f.cpu = (100. - 100. * (i - i0) as f64 / (t - t0) as f64).clamp(0., 100.);
                    }
                }
                self.prev = Some((t, i));
            }
            let mut p = PERFORMANCE_INFORMATION::default();
            if GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32) != 0 {
                let unit = p.PageSize as f64;
                f.total = p.PhysicalTotal as f64 * unit;
                f.used = (p.PhysicalTotal - p.PhysicalAvailable) as f64 * unit;
                f.cache = p.SystemCache as f64 * unit;
                f.commit = p.CommitTotal as f64 * unit;
                f.limit = p.CommitLimit as f64 * unit;
            }
        }
        self.counters.read(&mut f);
        network(&mut self.net, &mut f);
        afterburner(&mut f);
        self.nv.read(&mut f);
        f.volumes = volumes();
        f
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mahm_rejects_malformed_and_stale() {
        let mut f = Frame::default();
        let mut a = vec![0; 1356];
        for (off, v) in [
            (0, 0x4d41484du32),
            (4, 0x20000),
            (8, 32),
            (12, 1),
            (16, 1324),
            (20, 123),
            (1332, 64f32.to_bits()),
            (1352, 128),
        ] {
            a[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        a[32..47].copy_from_slice(b"CPU temperature");
        decode_mahm(&a, 155, &mut f);
        assert!(f.temp.is_nan());
        decode_mahm(&a[..100], 123, &mut f);
        assert!(!f.mahm);
        decode_mahm(&a, 123, &mut f);
        assert_eq!(f.temp, 64.);
    }
}
