![Pulse](docs/pulse.png)

<div align="center">

**English** · [Русский](README.ru.md)

[![Release](https://img.shields.io/github/v/release/soul1802/Pulse?color=60d8b0&label=Pulse)](https://github.com/soul1802/Pulse/releases/latest)
[![Windows build](https://github.com/soul1802/Pulse/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/soul1802/Pulse/actions/workflows/build.yml)
[![Downloads](https://img.shields.io/github/downloads/soul1802/Pulse/total?color=60d8b0)](https://github.com/soul1802/Pulse/releases)
![Windows x64](https://img.shields.io/badge/Windows-x64-418bca)
![Rust and egui](https://img.shields.io/badge/Rust-egui-e18d60)

**[Download Pulse.exe](https://github.com/soul1802/Pulse/releases/latest/download/Pulse.exe)** · [SHA-256](https://github.com/soul1802/Pulse/releases/latest/download/SHA256SUMS.txt) · [Release notes](https://github.com/soul1802/Pulse/releases/latest)

</div>

Pulse is a portable Windows x64 dashboard built in Rust with egui. It puts changing hardware readings next to the processes and services behind them. The interface is in Russian.

![Pulse overview with load charts, disk space, network transfer rates and pinned services](docs/overview.png)

*All four screenshots use synthetic data. They show the same UI as the release build.*

## First run

1. Save **Pulse.exe** to a writable folder and open it as a regular user. Pulse was tested on Windows 11 x64. It needs a graphics driver with OpenGL support.
2. Allow a few seconds for the first two samples. Choose **1 мин**, **5 мин** or **15 мин** and hover over the graph to read a timestamp and value.
3. Click a hardware card, process or pinned service to inspect it. Use **Ctrl+1** through **Ctrl+4** to switch tabs and **Ctrl+F** to search processes or services.

Pulse samples hardware every second, processes every two seconds and services about every six seconds. Pause freezes graphs and process readings. Service state continues to refresh. History stays in memory for up to 15 minutes. Pinning a service writes its name to `favorites.txt` beside the executable.

## Read the sensors

**Оборудование** shows individual logical processors, memory modules, GPU memory, drive activity, operating system, display and network adapter. Windows supplies the basic counters. CPU temperature, power and clock need MSI Afterburner with the corresponding hardware monitoring sources enabled. NVIDIA measurements use the installed NVML library and optional Afterburner readings. A dash means no value was available.

![Hardware and logical processor readings](docs/hardware.png)

The overview shows the first two fixed volumes. I/O rates cover all physical disks. Transfer rates sum active physical Ethernet and Wi-Fi adapters. The GPU panel targets the first NVIDIA device. Display and drive inventory are read at startup.

## Find a busy process

**Процессы** groups instances by executable name. Click a column heading to change the sort order. Select **Все процессы** or search by PID to inspect one instance. CPU percentages refer to the whole machine. Memory is the private working set.

![Grouped processes sorted by CPU use](docs/processes.png)

## Manage application services

**Службы** shows the Windows service list. Click the star to pin a service. Choose **Управляемые** to see supported entries on this computer. Pulse checks the service name, executable filename and current state before offering start, stop, restart or a switch between manual and automatic startup. Other services open in Windows Services.

![Service selection and confirmation controls](docs/services.png)

> [!IMPORTANT]
> Review the selected service before confirming. Interrupting a VPN, database or print service can disrupt an active task. Pulse requests elevation for the selected operation. It does not stop dependent services automatically. A shared PID reports totals for the host process.

## Build and verify

Use 64-bit Windows, stable Rust MSVC with rustfmt and Clippy, Visual Studio C++ Build Tools, a Windows SDK and PowerShell 7.

```powershell
./build.ps1
```

The script verifies formatting, runs Clippy, executes release tests, builds the default target and runs `Pulse.exe --self-test`. This read-only check samples CPU and RAM, enumerates drives, locates its own process and checks for running services. Output goes to `dist/Pulse.exe` and `dist/SHA256SUMS.txt`.

GitHub Actions runs the same script. A matching version tag such as `v1.0.0` publishes the verified artifact after the checks pass. To reproduce the documentation images, use `cargo run --locked --release --features demo -- --preview`. Only this combination uses sample data. A normal `--preview` writes local readings under `work/` and must stay private.

[Scalpel](https://github.com/soul1802/Scalpel) inspired the palette and navigation. See [attribution](NOTICE.txt).
