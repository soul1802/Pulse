#![windows_subsystem = "windows"]
mod control;
mod data;
mod lists;
mod overview;
#[cfg(any(test, feature = "demo"))]
mod sample;
mod sensors;
mod style;
#[cfg(test)]
mod tests;
use control::*;
use data::*;
use eframe::egui::{self, *};
use sensors::{Frame as Sample, Sampler};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use style::*;
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
    System::Threading::CreateMutexW,
    UI::WindowsAndMessaging::*,
};
const TITLE: &str = "Pulse — Системный монитор";
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--self-test") {
        std::process::exit(self_test().err().unwrap_or(0));
    }
    if args.get(1).map(String::as_str) == Some("--service") {
        let code = if args.len() == 4 {
            execute(&args[2], &args[3]).err().unwrap_or(0)
        } else {
            2
        };
        std::process::exit(code);
    }
    let test = args.iter().any(|a| a == "--preview");
    if test {
        std::fs::create_dir_all("work").expect("preview directory");
    }
    if !test {
        unsafe {
            let mutex = CreateMutexW(
                std::ptr::null(),
                0,
                windows_sys::core::w!("Local\\Pulse.Rust.Monitor.Desktop.v1"),
            );
            if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                let window = FindWindowW(std::ptr::null(), sensors::wide(TITLE).as_ptr());
                if !window.is_null() {
                    if IsIconic(window) != 0 {
                        ShowWindow(window, SW_RESTORE);
                    }
                    SetForegroundWindow(window);
                }
                return;
            }
        }
    }
    let (width, height) = if test && args.iter().any(|s| s == "--small") {
        (1000., 680.)
    } else {
        (1200., 832.)
    };
    let mut viewport = ViewportBuilder::default()
        .with_inner_size([width, height])
        .with_min_inner_size([980., 640.])
        .with_decorations(false)
        .with_title(TITLE);
    if test {
        viewport = viewport
            .with_active(false)
            .with_taskbar(false)
            .with_position([-3000., 0.]);
    }
    if let Ok(img) = image::load_from_memory_with_format(
        include_bytes!("../assets/Pulse.ico"),
        image::ImageFormat::Ico,
    ) {
        viewport = viewport.with_icon(IconData {
            width: img.width(),
            height: img.height(),
            rgba: img.to_rgba8().into_raw(),
        });
    }
    let opt = eframe::NativeOptions {
        viewport,
        centered: !test,
        vsync: true,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "Pulse",
        opt,
        Box::new(move |cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(Pulse::new(cc.egui_ctx.clone(), test)))
        }),
    ) {
        if test {
            let _ = std::fs::write("work/ui-error.txt", e.to_string());
            std::process::exit(8);
        } else {
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    sensors::wide(&e.to_string()).as_ptr(),
                    windows_sys::core::w!("Pulse"),
                    MB_ICONERROR,
                );
            }
        }
    }
}
enum Message {
    Frame(Box<Sample>),
    Info(Box<Inventory>),
    Apps(Vec<Proc>),
    Services(Vec<Service>),
    Result(String),
    Error(String),
}
fn launch(ctx: Context, tx: mpsc::SyncSender<Message>, refresh: Receiver<()>) {
    let (t, c) = (tx.clone(), ctx.clone());
    thread::spawn(move || {
        let mut reader = Sampler::new();
        loop {
            let now = Instant::now();
            let f = reader.sample();
            if t.send(Message::Frame(Box::new(f))).is_err() {
                break;
            }
            c.request_repaint();
            thread::sleep(Duration::from_secs(1).saturating_sub(now.elapsed()));
        }
    });
    let (t, c) = (tx.clone(), ctx.clone());
    thread::spawn(move || {
        let Ok(com) = wmi::COMLibrary::new() else {
            let _ = t.send(Message::Error("Системная информация недоступна".into()));
            return;
        };
        if let Ok(w) = wmi::WMIConnection::new(com) {
            let h = Inventory::read(&w, com);
            let _ = t.send(Message::Info(Box::new(h)));
            c.request_repaint();
        }
    });
    thread::spawn(move || {
        let Ok(w) = wmi::COMLibrary::new().and_then(wmi::WMIConnection::new) else {
            let _ = tx.send(Message::Error("Не удалось подключиться к WMI".into()));
            return;
        };
        let mut p = ProcReader::default();
        let mut ticks = 0;
        loop {
            let start = Instant::now();
            let msg = match p.read(&w) {
                Ok(v) => Message::Apps(v),
                Err(_) => Message::Error("Нет доступа к счётчикам процессов".into()),
            };
            if tx.send(msg).is_err() {
                break;
            }
            if ticks % 3 == 0 {
                let msg = match Service::read(&w) {
                    Ok(v) => Message::Services(v),
                    Err(_) => Message::Error("Не удалось получить службы".into()),
                };
                if tx.send(msg).is_err() {
                    break;
                }
            }
            ctx.request_repaint();
            ticks += 1;
            match refresh.recv_timeout(Duration::from_secs(2).saturating_sub(start.elapsed())) {
                Ok(()) => {
                    ticks = 0;
                    while refresh.try_recv().is_ok() {}
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
        }
    });
}
struct Pulse {
    rx: Receiver<Message>,
    tx: mpsc::SyncSender<Message>,
    refresh: Sender<()>,
    hist: VecDeque<Sample>,
    f: Sample,
    inv: Inventory,
    procs: Vec<Proc>,
    groups: Vec<Proc>,
    services: Vec<Service>,
    pins: Vec<String>,
    tab: usize,
    range: usize,
    paused: bool,
    sort: usize,
    rev: bool,
    group: bool,
    filter: usize,
    search: [String; 2],
    selected: String,
    pending: Option<(Service, Op)>,
    busy: bool,
    notice: String,
    notice_at: Instant,
    preview: bool,
    capturing: bool,
    created: Instant,
    reset: bool,
}
impl Pulse {
    fn new(ctx: Context, test: bool) -> Self {
        let (mut app, events) = Self::blank(test);
        #[cfg(feature = "demo")]
        if test {
            sample::load(&mut app);
            return app;
        }
        launch(ctx, app.tx.clone(), events);
        if let Ok(pins) = std::fs::read_to_string(pins_path()) {
            app.pins = pins.lines().map(str::to_owned).collect();
        }
        app
    }
    fn blank(test: bool) -> (Self, Receiver<()>) {
        let (tx, rx) = mpsc::sync_channel(24);
        let (refresh, events) = mpsc::channel();
        let pins = DEFAULT_PINS.iter().map(|n| n.to_string()).collect();
        (
            Self {
                rx,
                tx,
                refresh,
                hist: VecDeque::new(),
                f: Sample::default(),
                inv: Inventory::default(),
                procs: vec![],
                groups: vec![],
                services: vec![],
                pins,
                tab: 0,
                range: 0,
                paused: false,
                sort: 2,
                rev: true,
                group: true,
                filter: 0,
                search: Default::default(),
                selected: "PolynomMdmApiSvc".into(),
                pending: None,
                busy: false,
                notice: String::new(),
                notice_at: Instant::now(),
                preview: test,
                capturing: false,
                created: Instant::now(),
                reset: false,
            },
            events,
        )
    }
    fn notify(&mut self, s: String) {
        self.notice = s;
        self.notice_at = Instant::now();
    }
    fn switch(&mut self, n: usize) {
        if n != self.tab {
            self.tab = n;
            self.reset = true;
        }
    }
    fn update_data(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Message::Frame(f) => {
                    if !self.paused {
                        self.f = *f;
                        self.hist.push_back(self.f.clone());
                        while self
                            .hist
                            .front()
                            .is_some_and(|p| self.f.time.duration_since(p.time).as_secs() > 900)
                        {
                            self.hist.pop_front();
                        }
                    }
                }
                Message::Info(v) => self.inv = *v,
                Message::Apps(v) => {
                    if !self.paused {
                        self.groups = grouped(&v);
                        self.procs = v;
                    }
                }
                Message::Services(v) => self.services = v,
                Message::Result(s) => {
                    self.busy = false;
                    self.notify(s);
                    let _ = self.refresh.send(());
                }
                Message::Error(s) => self.notify(s),
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let w = r.width();
        let y = r.top() + 28.;
        block(ui, r, 0, PANEL);
        line(ui, 0., r.bottom() - 1., w, r.bottom() - 1., EDGE);
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let drag = ui.interact(
            rect(5., 5., w - 150., 45.),
            Id::new("drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
        }
        if drag.double_clicked() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!maximized))
        }
        block(ui, rect(19., y - 16., 32., 32.), 9, TEAL);
        let points = [
            (23., 1.),
            (29., 1.),
            (33., -8.),
            (37., 9.),
            (41., -1.),
            (47., -1.),
        ]
        .map(|(x, dy)| pos2(x, y + dy));
        ui.painter()
            .add(Shape::line(points.to_vec(), Stroke::new(2.4_f32, MINT)));
        text(ui, 61., y - 1., "Pulse", 22., FG, true);
        line(ui, 136., 16., 136., 40., EDGE);
        let mut x = 154.;
        for (i, (title, glyph, ww)) in [
            ("Обзор", "\u{E80F}", 100.),
            ("Оборудование", "\u{E950}", 162.),
            ("Процессы", "\u{E9D9}", 126.),
            ("Службы", "\u{E713}", 116.),
        ]
        .into_iter()
        .enumerate()
        {
            let rr = rect(x, 5., ww, 50.);
            let res = hit(ui, rr, ("tab", i));
            if res.clicked() {
                self.switch(i)
            }
            let active = self.tab == i;
            let col = if active {
                MINT
            } else if res.hovered() {
                FG
            } else {
                SUB
            };
            if active {
                block(ui, rect(x + 5., 53., ww - 10., 2.5), 1, MINT);
            }
            ico(ui, x + 22., y, glyph, 15., col);
            text(ui, x + 39., y - 1., title, 14., col, true);
            x += ww + 2.;
        }
        let status = if self.paused {
            "На паузе"
        } else if self.hist.is_empty() {
            "Загрузка"
        } else {
            "Мониторинг"
        };
        let color = if self.paused { AMBER } else { MINT };
        let sr = rect(w - 308., 12., 146., 32.);
        let resp = hit(ui, sr, "pause")
            .on_hover_text("Приостановить или продолжить обновление графиков и процессов");
        if resp.hovered() {
            block(ui, sr, 6, ROW);
        }
        dot(ui, sr.left() + 14., y, 6., color.gamma_multiply(0.13));
        dot(ui, sr.left() + 14., y, 3., color);
        text(ui, sr.left() + 26., y - 1., status, 13., color, true);
        ico(
            ui,
            sr.right() - 17.,
            y,
            if self.paused { "\u{E768}" } else { "\u{E769}" },
            13.,
            SUB,
        );
        if resp.clicked() {
            self.paused = !self.paused;
            if !self.paused {
                let _ = self.refresh.send(());
            }
        }
        line(ui, w - 151., 16., w - 151., 40., EDGE);
        for (i, g) in [
            "\u{E921}",
            if maximized { "\u{E923}" } else { "\u{E922}" },
            "\u{E8BB}",
        ]
        .into_iter()
        .enumerate()
        {
            let rr = rect(w - 143. + i as f32 * 46., 5., 46., 44.);
            let res = hit(ui, rr, ("window", i));
            if res.hovered() {
                block(
                    ui,
                    rr,
                    4,
                    if i == 2 {
                        Color32::from_rgb(181, 52, 60)
                    } else {
                        ROW
                    },
                );
            }
            ico(ui, rr.center().x, y, g, 12., FG);
            if res.clicked() {
                ui.ctx().send_viewport_cmd(match i {
                    0 => ViewportCommand::Minimized(true),
                    1 => ViewportCommand::Maximized(!maximized),
                    _ => ViewportCommand::Close,
                })
            }
        }
        if !maximized {
            self.resize(ui, ui.ctx().screen_rect());
        }
    }
    fn resize(&self, ui: &Ui, r: Rect) {
        use egui::ResizeDirection::*;
        let b = 5.;
        let w = r.width();
        let h = r.height();
        for (dir, area, cursor) in [
            (
                West,
                rect(0., 10., b, h - 20.),
                CursorIcon::ResizeHorizontal,
            ),
            (
                East,
                rect(w - b, 10., b, h - 20.),
                CursorIcon::ResizeHorizontal,
            ),
            (North, rect(10., 0., w - 20., b), CursorIcon::ResizeVertical),
            (
                South,
                rect(10., h - b, w - 20., b),
                CursorIcon::ResizeVertical,
            ),
            (
                NorthEast,
                rect(w - 10., 0., 10., 10.),
                CursorIcon::ResizeNeSw,
            ),
            (
                SouthWest,
                rect(0., h - 10., 10., 10.),
                CursorIcon::ResizeNeSw,
            ),
            (NorthWest, rect(0., 0., 10., 10.), CursorIcon::ResizeNwSe),
            (
                SouthEast,
                rect(w - 10., h - 10., 10., 10.),
                CursorIcon::ResizeNwSe,
            ),
        ] {
            let res = ui
                .interact(area, Id::new(("resize", dir as u8)), Sense::drag())
                .on_hover_cursor(cursor);
            if res.drag_started() {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
    fn footer(&self, ui: &Ui, r: Rect) {
        let y = r.center().y;
        let w = r.width();
        block(ui, r, 0, PANEL);
        line(ui, 0., r.top(), w, r.top(), EDGE);
        ico(ui, 28., y, "\u{E823}", 13., MUTED);
        text(
            ui,
            43.,
            y,
            &format!("Время работы   {}", dur(self.f.up)),
            12.5,
            SUB,
            false,
        );
        if !self.notice.is_empty() && self.notice_at.elapsed().as_secs() < 8 {
            center(ui, w * 0.52, y, &self.notice, 13., AMBER, true);
        } else {
            line(ui, 235., y - 7., 235., y + 7., EDGE);
            text(
                ui,
                254.,
                y,
                &format!(
                    "{} процессов    ·    {} служб",
                    self.procs.len(),
                    self.services.len()
                ),
                12.5,
                MUTED,
                false,
            );
        }
        end(
            ui,
            w - 22.,
            y,
            &format!(
                "{}     ·     {}",
                if self.paused {
                    "Снимок"
                } else {
                    "Обновлено"
                },
                self.f.stamp
            ),
            12.5,
            SUB,
            false,
        );
    }
    fn preview(&mut self, ctx: &Context) {
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(pic) = image {
            if self.services.is_empty()
                || self.procs.is_empty()
                || self.hist.len() < 2
                || !self.f.cpu.is_finite()
                || !(0.0..=100.0).contains(&self.f.ram())
                || self.f.volumes.is_empty()
            {
                std::process::exit(9);
            }
            let bytes = pic
                .pixels
                .iter()
                .flat_map(|p| p.to_array())
                .collect::<Vec<_>>();
            image::save_buffer(
                format!(
                    "work/{}{}.png",
                    if cfg!(feature = "demo") {
                        "demo"
                    } else {
                        "screen"
                    },
                    self.tab
                ),
                &bytes,
                pic.width() as u32,
                pic.height() as u32,
                image::ColorType::Rgba8,
            )
            .expect("save preview");
            self.capturing = false;
            if self.tab == 3 {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            self.switch(self.tab + 1);
            ctx.request_repaint();
        } else if !self.capturing
            && self.created.elapsed().as_secs() >= if cfg!(feature = "demo") { 1 } else { 10 }
        {
            self.capturing = true;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        if self.created.elapsed().as_secs() >= 24 {
            std::process::exit(7);
        }
        ctx.request_repaint_after(Duration::from_millis(150));
    }
}
impl Pulse {
    fn render(&mut self, ctx: &Context) {
        self.update_data();
        if self.pending.is_none() {
            for (i, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
                .into_iter()
                .enumerate()
            {
                if ctx.input_mut(|input| input.consume_key(Modifiers::CTRL, key)) {
                    self.switch(i);
                }
            }
        }
        CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let (w, h) = (screen.width(), screen.height());
                self.header(ui, rect(0., 0., w, 56.));
                let content = rect(20., 56., w - 40., h - 90.);
                match self.tab {
                    0 => self.overview(ui, content),
                    1 => self.hardware(ui, content),
                    2 => self.processes(ui, content),
                    _ => self.services_ui(ui, content),
                }
                self.footer(ui, rect(0., h - 34., w, 34.));
                self.reset = false;
            });
        self.confirm(ctx);
    }
}
impl eframe::App for Pulse {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.render(ctx);
        if self.preview {
            self.preview(ctx);
        }
    }
}

// Read-only health check for packaged builds. GPU, network and optional vendor sensors
// can be missing on headless runners. Do not write host details to the build log.
fn self_test() -> Result<(), i32> {
    let mut sampler = Sampler::new();
    let mut apps = ProcReader::default();
    let com = wmi::COMLibrary::new().map_err(|_| 10)?;
    let w = wmi::WMIConnection::new(com).map_err(|_| 11)?;
    let _ = sampler.sample();
    apps.read(&w).map_err(|_| 12)?;
    thread::sleep(Duration::from_millis(1150));
    let f = sampler.sample();
    if !(0. ..=100.).contains(&f.cpu) || !(0. ..=100.).contains(&f.ram()) || f.total <= 0. {
        return Err(13);
    }
    if f.volumes.is_empty() || f.volumes.iter().any(|d| d.total < d.free) {
        return Err(14);
    }
    let ps = apps.read(&w).map_err(|_| 12)?;
    if !ps.iter().any(|p| p.pid == std::process::id()) || !ps.iter().any(|p| p.cpu.is_finite()) {
        return Err(15);
    }
    let services = Service::read(&w).map_err(|_| 16)?;
    if services.is_empty() || !services.iter().any(|s| s.running()) {
        return Err(17);
    }
    Ok(())
}
