//! Deterministic fixtures for headless interaction tests and optional documentation renders.
//! This module is excluded from a standard build.
use super::*;
use sensors::{Network, Volume, GB, MB};

pub fn load(a: &mut Pulse) {
    a.inv = Inventory {
        cpu: "AMD Ryzen 7 7700".into(),
        gpu: "NVIDIA GeForce RTX 4070".into(),
        os: "Windows 11 Pro".into(),
        board: "B650 Pro".into(),
        bios: "F12".into(),
        ram: "DDR5  ·  5600 МТ/с".into(),
        modules: "2 × 16 ГБ  ·  DDR5".into(),
        cores: "8 ядер   /   16 потоков".into(),
        driver: "32.0.15.7602".into(),
        monitor: "2560 × 1440  ·  144 Гц".into(),
        storage: "NVMe SSD 1 TB".into(),
        health: "Исправен".into(),
        bus: "PCIe 4.0".into(),
        firmware: "1.0".into(),
    };
    let now = Instant::now();
    for i in 0..=60 {
        let t = i as f64;
        let f = Sample {
            time: now - Duration::from_secs(60 - i),
            stamp: format!("12:{:02}:{:02}", i / 60, i % 60),
            up: 7260 + i,
            cpu: 34. + 14. * (t * 0.41).sin() + 10. * (t * 1.12).cos() + 6. * (t * 2.7).sin(),
            clock: 4600.,
            temp: 61.,
            power: 57.,
            gpu: 45. + 24. * (t * 0.24).sin() + 9. * (t * 0.66).cos(),
            gtemp: 54.,
            gpower: 107.,
            gclock: 2370.,
            vused: 4.7 * GB,
            vtotal: 12. * GB,
            mclock: 10500.,
            fanpct: 45.,
            fan: 1240.,
            fan2: 1230.,
            total: 32. * GB,
            used: (14. + 2. * (t * 0.085).sin() + t * 0.06) * GB,
            commit: 21. * GB,
            limit: 48. * GB,
            cache: 9. * GB,
            read: 43. * MB,
            write: 3.5 * MB,
            busy: 15.,
            latency: 0.21,
            iops: 410.,
            volumes: vec![
                Volume {
                    letter: "C:".into(),
                    free: 95. * GB,
                    total: 300. * GB,
                },
                Volume {
                    letter: "D:".into(),
                    free: 345. * GB,
                    total: 631. * GB,
                },
            ],
            net: Network {
                name: "Ethernet".into(),
                model: "Gigabit Ethernet".into(),
                speed: 1_000_000_000,
            },
            rx: MB * (11. + 6. * (t * 0.37).cos() + 2. * (t * 1.6).sin()),
            tx: MB * (3.1 + 1.5 * (t * 0.51).sin()),
            cores: (1..=16).map(|k| ((k * 31) % 89) as f64).collect(),
            mahm: true,
            nvml: true,
        };
        a.hist.push_back(f);
    }
    a.f = a.hist.back().unwrap().clone();
    for (i, (name, cpu, ram)) in [
        ("studio", 8.6, 3150.),
        ("browser", 6.4, 2200.),
        ("renderer", 4.1, 1300.),
        ("postgres", 2.4, 880.),
        ("explorer", 1.3, 210.),
        ("steamservice", 0.7, 170.),
        ("worker", 0.4, 250.),
        ("Pulse", 0.2, 62.),
        ("spoolsv", 0.1, 40.),
        ("SearchIndexer", 0.1, 114.),
        ("audio", 0.1, 31.),
        ("svchost", 0.1, 32.),
        ("scheduler", 0., 51.),
        ("browser", 0.4, 540.),
        ("svchost", 0.2, 40.),
        ("svchost", 0.1, 32.),
        ("worker", 0.2, 140.),
        ("worker", 0.2, 174.),
        ("Update", 0., 25.),
        ("System", 0.1, 9.),
    ]
    .into_iter()
    .enumerate()
    {
        a.procs.push(Proc {
            name: name.into(),
            cpu,
            ram: ram * MB,
            count: 1,
            pid: 1000 + 4 * i as u32,
        });
    }
    a.groups = grouped(&a.procs);
    a.pins = vec![
        "PostgreSQL".into(),
        "Steam Client Service".into(),
        "Spooler".into(),
        "WSearch".into(),
    ];
    a.selected = "PostgreSQL".into();
    for (name, title, exe, pid) in [
        ("PostgreSQL", "PostgreSQL", "pg_ctl", 1012),
        (
            "Steam Client Service",
            "Steam Client Service",
            "steamservice",
            1020,
        ),
        ("Spooler", "Диспетчер печати", "spoolsv", 1032),
        ("WSearch", "Windows Search", "SearchIndexer", 1036),
        ("Appinfo", "Сведения о приложении", "svchost", 1044),
        ("Audiosrv", "Windows Audio", "svchost", 1056),
        ("BITS", "Фоновая передача данных", "svchost", 0),
        ("DPS", "Служба политики диагностики", "svchost", 1060),
        ("EventLog", "Журнал событий Windows", "svchost", 1060),
        ("Schedule", "Планировщик заданий", "svchost", 1044),
        ("Diag", "Диагностика", "worker", 0),
        ("Sample", "Обновление", "worker", 0),
    ] {
        a.services.push(Service {
            name: name.into(),
            display_name: title.into(),
            process_id: pid,
            accept_stop: pid != 0,
            path: Some(format!(r#""C:\Applications\{exe}.exe""#)),
            description: None,
            state: if pid == 0 { "Stopped" } else { "Running" }.into(),
            start_mode: if pid == 0 { "Manual" } else { "Auto" }.into(),
        });
    }
}
