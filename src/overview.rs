use super::*;
use sensors::{GB, NA};
impl Pulse {
    pub fn overview(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let w = r.width();
        let mut y = r.top() + 32.;
        text(ui, x, y, "Обзор системы", 23., FG, true);
        line(ui, x + 195., y - 9., x + 195., y + 9., EDGE);
        text(ui, x + 212., y, &self.inv.os, 13., MUTED, false);
        let rw = 66.;
        let start = r.right() - rw * 3. - 6.;
        end(ui, start - 13., y, "История", 13., MUTED, false);
        ui.painter().rect(
            rect(start, y - 16., 3. * rw + 6., 32.),
            6,
            PANEL,
            Stroke::new(1.0_f32, EDGE),
            StrokeKind::Inside,
        );
        for (i, t) in ["1 мин", "5 мин", "15 мин"].iter().enumerate() {
            let rr = rect(start + 3. + rw * i as f32, y - 13., rw, 26.);
            let res = hit(ui, rr, ("range", i));
            if res.clicked() {
                self.range = i
            }
            let sel = i == self.range;
            if sel || res.hovered() {
                block(ui, rr, 4, if sel { TEAL } else { ROW });
            }
            center(
                ui,
                rr.center().x,
                y,
                t,
                12.5,
                if sel { MINT } else { SUB },
                sel,
            );
        }
        let gap = 14.;
        let card_w = (w - gap * 2.) / 3.;
        let room = r.height() - 64. - gap * 2. - 16.;
        let ch = (room * 0.358).max(167.);
        let mid = (room * 0.286).max(144.);
        let bottom = room - ch - mid;
        y = r.top() + 64.;
        let f = &self.f;
        let range = [60., 300., 900.][self.range];
        let mut go = None;
        let cards: [(&str, &str, &str, Color32, f64, f64, Metric); 3] = [
            (
                "Процессор",
                "\u{E950}",
                &self.inv.cpu,
                MINT,
                f.cpu,
                f.temp,
                |p| p.cpu,
            ),
            (
                "Видеокарта",
                "\u{E7F4}",
                &self.inv.gpu,
                BLUE,
                f.gpu,
                f.gtemp,
                |p| p.gpu,
            ),
            (
                "Память",
                "\u{EEA0}",
                &self.inv.ram,
                PURPLE,
                f.ram(),
                NA,
                Sample::ram,
            ),
        ];
        for (i, (name, icon, model, c, load, temp, metric)) in cards.into_iter().enumerate() {
            let l = x + (card_w + gap) * i as f32;
            let a = rect(l, y, card_w, ch);
            let xx = l + 18.;
            let right = a.right() - 18.;
            let res = hit(ui, a, ("card", i));
            if res.clicked() {
                go = Some(1);
            }
            panel(ui, a);
            if res.hovered() {
                ui.painter().rect_stroke(
                    a,
                    9,
                    Stroke::new(1.0_f32, c.gamma_multiply(0.65)),
                    StrokeKind::Inside,
                );
            }
            icon_title(ui, xx, y + 25., icon, name, c);
            if i < 2 {
                pill(
                    ui,
                    right,
                    y + 25.,
                    &value(temp, 0, " °C"),
                    if temp >= 85. {
                        AMBER
                    } else if temp.is_nan() {
                        MUTED
                    } else {
                        c
                    },
                );
            } else {
                pill(ui, right, y + 25., &value(f.total / GB, 0, " ГБ"), c);
            }
            let pct = if load.is_finite() {
                format!("{load:.0}")
            } else {
                "—".into()
            };
            let large = ch > 195.;
            let val_y = y + if large { 67. } else { 57. };
            let t = text(
                ui,
                xx - 1.,
                val_y,
                &pct,
                if large { 37. } else { 31. },
                FG,
                true,
            );
            text(ui, t.right() + 4., val_y + 4., "%", 21., c, true);
            let mx = t.right() + 36.;
            fit(ui, pos2(mx, val_y + 5.), right - mx, model, 13., SUB, false);
            let gy = val_y + if large { 33. } else { 26. };
            graph(
                ui,
                rect(xx, gy, right - xx, y + ch - 52. - gy),
                &self.hist,
                range,
                &[(metric, c, "")],
                false,
            );
            let (left_s, right_s) = match i {
                0 => (value(f.clock / 1000., 2, " ГГц"), value(f.power, 1, " Вт")),
                1 => (
                    value(f.gclock, 0, " МГц"),
                    format!("VRAM   {}", pair(f.vused, f.vtotal)),
                ),
                _ => (
                    format!("Занято   {}", gb(f.used)),
                    format!("Свободно   {}", gb(f.total - f.used)),
                ),
            };
            text(ui, xx, a.bottom() - 24., &left_s, 13., SUB, true);
            end(ui, right, a.bottom() - 24., &right_s, 13., SUB, true);
        }
        let lw = (w - gap) * 0.554;
        let rx = x + lw + gap;
        let rw = w - lw - gap;
        y += ch + gap;
        let dl = rect(x, y, lw, mid);
        panel(ui, dl);
        icon_title(ui, x + 18., y + 24., "\u{EDA2}", "Накопитель", MINT);
        end(
            ui,
            dl.right() - 18.,
            y + 24.,
            &self.inv.storage,
            13.,
            SUB,
            false,
        );
        let n = f.volumes.len().clamp(1, 2);
        let step = (mid - 84.) / n as f32;
        for (idx, d) in f.volumes.iter().take(2).enumerate() {
            let cy = y + 44. + step * (idx as f32 + 0.5);
            let ratio = 1. - d.free / d.total;
            let col = if ratio > 0.85 { AMBER } else { MINT };
            text(ui, x + 19., cy, &d.letter, 15., FG, true);
            let info = format!("{} из {} свободно", gb(d.free), gb(d.total));
            let x2 = dl.right() - 18.;
            let size = end(
                ui,
                x2,
                cy,
                &info,
                13.,
                if ratio > 0.85 { AMBER } else { SUB },
                false,
            );
            bar(
                ui,
                rect(x + 58., cy - 3.5, size.left() - x - 78., 7.),
                ratio,
                col,
            );
        }
        if f.volumes.is_empty() {
            text(
                ui,
                x + 18.,
                y + mid / 2.,
                "Нет доступных разделов",
                13.,
                MUTED,
                false,
            );
        }
        let by = dl.bottom() - 22.;
        line(ui, x + 18., by - 20., dl.right() - 18., by - 20., EDGE);
        text(
            ui,
            x + 18.,
            by,
            &format!("Чтение   {}", rate(f.read)),
            13.,
            FG,
            false,
        );
        center(
            ui,
            dl.center().x,
            by,
            &format!("Запись   {}", rate(f.write)),
            13.,
            FG,
            false,
        );
        end(
            ui,
            dl.right() - 18.,
            by,
            &format!("Занятость   {}", percent(f.busy)),
            13.,
            SUB,
            false,
        );
        panel(ui, rect(rx, y, rw, mid));
        icon_title(ui, rx + 18., y + 24., "\u{E839}", "Сеть", BLUE);
        end(
            ui,
            r.right() - 18.,
            y + 24.,
            if f.net.name.is_empty() {
                "Нет подключения"
            } else {
                &f.net.name
            },
            13.,
            SUB,
            false,
        );
        for (i, (name, icon, c, num)) in [
            ("Приём", "\u{E74B}", MINT, f.rx),
            ("Отдача", "\u{E74A}", BLUE, f.tx),
        ]
        .into_iter()
        .enumerate()
        {
            let l = rx + 18. + (rw - 20.) * 0.5 * i as f32;
            let yy = y + 58.;
            ico(ui, l + 8., yy, icon, 13., c);
            text(ui, l + 23., yy, name, 13., SUB, false);
            text(ui, l + 78., yy - 1., &rate(num), 16., c, true);
        }
        graph(
            ui,
            rect(rx + 18., y + 85., rw - 36., mid - 102.),
            &self.hist,
            range,
            &[(|v| v.rx, MINT, "↓"), (|v| v.tx, BLUE, "↑")],
            true,
        );
        y += mid + gap;
        let row_count = (((bottom - 48.) / 31.).floor() as usize).clamp(2, 8);
        let dy = (bottom - 52.) / row_count as f32;
        let mut selected = None;
        for (i, (l, ww, txt, icon, more)) in [
            (x, lw, "Нагрузка по процессам", "\u{E9D9}", "Все процессы"),
            (rx, rw, "Избранные службы", "\u{E735}", "Все службы"),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(l, y, ww, bottom);
            panel(ui, area);
            icon_title(
                ui,
                l + 18.,
                y + 23.,
                icon,
                txt,
                if i == 0 { MINT } else { AMBER },
            );
            let link = hit(
                ui,
                rect(area.right() - 144., y + 6., 134., 34.),
                ("more", i),
            );
            if link.clicked() {
                go = Some(i + 2);
            }
            let color = if link.hovered() { FG } else { MINT };
            end(ui, area.right() - 37., y + 23., more, 13., color, true);
            ico(ui, area.right() - 22., y + 24., "\u{E76C}", 10., color);
            line(ui, l + 16., y + 45., area.right() - 16., y + 45., EDGE);
            if i == 0 {
                if self.groups.is_empty() {
                    text(ui, l + 19., y + 70., "Получаем данные…", 13., MUTED, false);
                }
                for (j, p) in self.groups.iter().take(row_count).enumerate() {
                    let yy = y + 46. + dy * (j as f32 + 0.5);
                    let rr = rect(l + 9., yy - dy / 2., ww - 18., dy);
                    let resp = hit(ui, rr, ("process-home", j));
                    if resp.hovered() {
                        block(ui, rr, 4, ROW);
                    }
                    if resp.clicked() {
                        go = Some(2);
                        selected = Some(p.name.clone());
                    }
                    let title = if p.count > 1 {
                        format!("{}  ({})", p.name, p.count)
                    } else {
                        p.name.clone()
                    };
                    fit(ui, pos2(l + 19., yy), ww * 0.37, &title, 14., FG, true);
                    bar(
                        ui,
                        rect(l + ww * 0.42, yy - 2.5, ww * 0.22, 5.),
                        p.cpu / 100.,
                        MINT,
                    );
                    end(ui, l + ww * 0.78, yy, &percent(p.cpu), 13.5, MINT, true);
                    end(ui, area.right() - 18., yy, &memory(p.ram), 13., SUB, false);
                }
            } else {
                let pinned: Vec<_> = self
                    .pins
                    .iter()
                    .filter_map(|n| self.services.iter().find(|s| &s.name == n))
                    .collect();
                if pinned.is_empty() {
                    text(
                        ui,
                        l + 18.,
                        y + 70.,
                        if self.services.is_empty() {
                            "Получаем данные…"
                        } else {
                            "Добавьте службу через звезду на вкладке «Службы»."
                        },
                        13.,
                        MUTED,
                        false,
                    );
                }
                for (j, s) in pinned.iter().take(row_count).enumerate() {
                    let yy = y + 46. + dy * (j as f32 + 0.5);
                    let rr = rect(l + 9., yy - dy / 2., ww - 18., dy);
                    let resp = hit(ui, rr, ("service-home", j));
                    if resp.hovered() {
                        block(ui, rr, 4, ROW);
                    }
                    if resp.clicked() {
                        go = Some(3);
                        selected = Some(s.name.clone());
                    }
                    let col = if s.running() { MINT } else { MUTED };
                    dot(ui, l + 22., yy, 3.5, col);
                    fit(ui, pos2(l + 36., yy), ww - 238., s.display(), 14., FG, true);
                    let cpu = self
                        .procs
                        .iter()
                        .find(|p| p.pid == s.process_id)
                        .map(|p| p.cpu)
                        .unwrap_or(NA);
                    end(ui, area.right() - 142., yy, &percent(cpu), 13., SUB, false);
                    end(ui, area.right() - 35., yy, s.state_ru(), 13., col, false);
                    ico(ui, area.right() - 19., yy, "\u{E76C}", 10., MUTED);
                }
            }
        }
        if let Some(page) = go {
            if page == 2 {
                self.search[0] = selected.unwrap_or_default();
                self.group = true;
            } else if page == 3 {
                self.filter = 0;
                self.search[1].clear();
                if let Some(name) = selected {
                    self.selected = name;
                }
            }
            self.switch(page);
        }
    }
}

fn metrics(ui: &Ui, r: Rect, rows: &[(&str, String)]) {
    let h = r.height() / rows.len() as f32;
    for (i, (key, val)) in rows.iter().enumerate() {
        let y = r.top() + h * (i as f32 + 0.5);
        let value = if val.trim().is_empty() { "—" } else { val };
        if i > 0 {
            line(ui, r.left(), y - h / 2., r.right(), y - h / 2., EDGE);
        }
        let left = text(ui, r.left(), y, key, 13., SUB, false);
        let width = r.right() - left.right() - 14.;
        if ui
            .painter()
            .layout_no_wrap(value.into(), font(14., true), FG)
            .size()
            .x
            > width
        {
            fit(ui, pos2(left.right() + 14., y), width, value, 13., FG, true);
        } else {
            end(ui, r.right(), y, value, 14., FG, true);
        }
    }
}
impl Pulse {
    pub fn hardware(&mut self, ui: &mut Ui, r: Rect) {
        let f = &self.f;
        let h = &self.inv;
        let y = r.top() + 31.;
        text(ui, r.left(), y, "Оборудование", 23., FG, true);
        let status = match (f.mahm, f.nvml) {
            (true, true) => "MSI Afterburner   ·   NVIDIA   ·   Windows",
            (true, false) => "MSI Afterburner   ·   Windows",
            (false, true) => "NVIDIA   ·   Windows   ·   Запустите MSI Afterburner для датчиков ЦП",
            _ => "Windows   ·   Запустите MSI Afterburner для дополнительных датчиков",
        };
        end(ui, r.right(), y, status, 13., SUB, false);
        let outer = rect(r.left(), r.top() + 63., r.width(), r.height() - 71.);
        ui.scope_builder(UiBuilder::new().max_rect(outer), |u| {
            u.set_clip_rect(outer);
            ScrollArea::vertical()
                .id_salt("hardware")
                .auto_shrink([false, false])
                .show(u, |ui| {
                    let count = f.cores.len().max(sensors::threads()).max(1);
                    let top = 245. + ((count.div_ceil(4)).saturating_sub(3) as f32 * 32.);
                    let height = (outer.height() - 8.).max(top + 384.);
                    let (bounds, _) = ui.allocate_exact_size(
                        vec2(
                            ui.available_width() - if height > outer.height() { 10. } else { 0. },
                            height,
                        ),
                        Sense::hover(),
                    );
                    let (x, y, w) = (bounds.left(), bounds.top(), bounds.width());
                    let lw = (w - 14.) * 0.55;
                    let rx = x + lw + 14.;
                    let rw = w - lw - 14.;
                    let row = (height - top - 28.) / 2.;
                    let y2 = y + top + 14.;
                    let y3 = y2 + row + 14.;
                    for (l, t, ww, hh, icon, label, color) in [
                        (x, y, lw, top, "\u{E950}", "Процессор", MINT),
                        (rx, y, rw, top, "\u{E7F4}", "Видеокарта", BLUE),
                        (x, y2, lw, row, "\u{EEA0}", "Оперативная память", PURPLE),
                        (rx, y2, rw, row, "\u{EDA2}", "Накопитель", AMBER),
                        (x, y3, lw, row, "\u{E770}", "Система", MINT),
                        (rx, y3, rw, row, "\u{E839}", "Сетевой адаптер", BLUE),
                    ] {
                        panel(ui, rect(l, t, ww, hh));
                        icon_title(ui, l + 18., t + 24., icon, label, color);
                    }
                    end(ui, x + lw - 18., y + 24., &h.cpu, 14., FG, true);
                    let heat = self.hist.iter().map(|p| p.temp).fold(NA, f64::max);
                    for (i, (caption, v)) in [
                        ("Загрузка", percent(f.cpu)),
                        ("Частота", value(f.clock / 1000., 2, " ГГц")),
                        ("Температура", value(f.temp, 0, " °C")),
                        ("Мощность", value(f.power, 1, " Вт")),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let xx = x + 20. + (lw - 28.) / 4. * i as f32;
                        text(ui, xx, y + 60., caption, 12.5, MUTED, false);
                        text(
                            ui,
                            xx,
                            y + 85.,
                            &v,
                            20.,
                            if i == 0 { MINT } else { FG },
                            true,
                        );
                    }
                    line(ui, x + 18., y + 110., x + lw - 18., y + 110., EDGE);
                    text(ui, x + 18., y + 130., &h.cores, 13., SUB, true);
                    end(
                        ui,
                        x + lw - 18.,
                        y + 130.,
                        &format!("Пик за 15 мин   {}", value(heat, 0, " °C")),
                        13.,
                        SUB,
                        false,
                    );
                    let cw = (lw - 20.) / 4.;
                    for i in 0..count {
                        let left = x + 18. + (i % 4) as f32 * cw;
                        let cy = y + 158. + (i / 4) as f32 * 31.;
                        let v = f.cores.get(i).copied().unwrap_or(NA);
                        text(ui, left, cy, &format!("{:02}", i + 1), 12., MUTED, false);
                        bar(ui, rect(left + 22., cy - 3., cw - 83., 6.), v / 100., MINT);
                        end(ui, left + cw - 20., cy, &value(v, 0, "%"), 12., FG, true);
                    }
                    end(ui, bounds.right() - 18., y + 24., &h.gpu, 13.5, FG, true);
                    let detail = |l, t, width, hh| rect(l + 18., t + 43., width - 36., hh - 54.);
                    metrics(
                        ui,
                        detail(rx, y, rw, top),
                        &[
                            (
                                "Загрузка и температура",
                                format!("{}   ·   {}", percent(f.gpu), value(f.gtemp, 0, " °C")),
                            ),
                            (
                                "Частота ядра / памяти",
                                format!(
                                    "{}  /  {}",
                                    value(f.gclock, 0, ""),
                                    value(f.mclock, 0, " МГц")
                                ),
                            ),
                            ("Видеопамять", pair(f.vused, f.vtotal)),
                            ("Мощность", value(f.gpower, 1, " Вт")),
                            (
                                "Вентиляторы",
                                if f.fan.is_nan() {
                                    percent(f.fanpct)
                                } else if f.fan2.is_nan() {
                                    value(f.fan, 0, " об/мин")
                                } else {
                                    format!(
                                        "{}  /  {}",
                                        value(f.fan, 0, ""),
                                        value(f.fan2, 0, " об/мин")
                                    )
                                },
                            ),
                            ("Драйвер", h.driver.clone()),
                        ],
                    );
                    pill(ui, x + lw - 18., y2 + 24., &percent(f.ram()), PURPLE);
                    metrics(
                        ui,
                        detail(x, y2, lw, row),
                        &[
                            ("Модули", h.modules.clone()),
                            ("Тип и скорость", h.ram.clone()),
                            ("Занято / всего", pair(f.used, f.total)),
                            ("Выделено / лимит", pair(f.commit, f.limit)),
                            ("Системный кэш", gb(f.cache)),
                        ],
                    );
                    pill(
                        ui,
                        bounds.right() - 18.,
                        y2 + 24.,
                        if h.health.is_empty() {
                            "Нет данных"
                        } else {
                            &h.health
                        },
                        if h.health == "Исправен" {
                            MINT
                        } else {
                            AMBER
                        },
                    );
                    metrics(
                        ui,
                        detail(rx, y2, rw, row),
                        &[
                            ("Модель", h.storage.clone()),
                            ("Тип и прошивка", format!("{}   ·   {}", h.bus, h.firmware)),
                            ("Время активности", percent(f.busy)),
                            (
                                "Чтение / запись",
                                format!("{}  /  {}", rate(f.read), rate(f.write)),
                            ),
                            (
                                "Задержка / IOPS",
                                format!(
                                    "{}  /  {}",
                                    value(f.latency, 2, " мс"),
                                    value(f.iops, 0, "")
                                ),
                            ),
                        ],
                    );
                    metrics(
                        ui,
                        detail(x, y3, lw, row),
                        &[
                            ("Материнская плата", h.board.clone()),
                            ("Версия BIOS", h.bios.clone()),
                            ("Дисплей", h.monitor.clone()),
                            ("ОС", h.os.clone()),
                            ("Время работы", dur(f.up)),
                        ],
                    );
                    metrics(
                        ui,
                        detail(rx, y3, rw, row),
                        &[
                            ("Модель", f.net.model.clone()),
                            (
                                "Интерфейс",
                                if f.net.name.is_empty() {
                                    "Нет подключения".into()
                                } else {
                                    f.net.name.clone()
                                },
                            ),
                            (
                                "Скорость соединения",
                                value(f.net.speed as f64 / 1e6, 0, " Мбит/с"),
                            ),
                            ("Приём", rate(f.rx)),
                            ("Отдача", rate(f.tx)),
                        ],
                    );
                });
        });
    }
}
