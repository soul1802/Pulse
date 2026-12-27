use super::*;
fn search(ui: &mut Ui, r: Rect, txt: &mut String, id: &str, label: &str) -> bool {
    let old = txt.clone();
    let field = Id::new(id);
    let focus = ui.memory(|m| m.has_focus(field));
    ui.painter().rect(
        r,
        6,
        PANEL,
        Stroke::new(1.0_f32, if focus { MINT } else { EDGE }),
        StrokeKind::Inside,
    );
    ico(ui, r.left() + 17., r.center().y, "\u{E721}", 14., MUTED);
    let input = ui.put(
        rect(
            r.left() + 32.,
            r.top() + 5.,
            r.width() - 66.,
            r.height() - 10.,
        ),
        TextEdit::singleline(txt)
            .id(field)
            .char_limit(180)
            .font(font(14., false))
            .frame(false)
            .vertical_align(Align::Center)
            .hint_text(label),
    );
    if ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F)) {
        input.request_focus();
    }
    if !txt.is_empty() {
        let clear = hit(
            ui,
            rect(r.right() - 30., r.top() + 2., 28., r.height() - 4.),
            ("clear", id),
        );
        ico(ui, r.right() - 16., r.center().y, "\u{E711}", 11., SUB);
        if clear.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
            txt.clear();
        }
    }
    *txt != old
}
fn data_header(ui: &Ui, r: Rect, txt: &str, stat: &str) {
    let t = text(ui, r.left(), r.top() + 31., txt, 23., FG, true);
    text(ui, t.right() + 18., r.top() + 34., stat, 13., MUTED, false);
}
fn header_cell(ui: &Ui, x: f32, y: f32, s: &str) {
    text(ui, x, y, s, 13., SUB, true);
}
impl Pulse {
    pub fn processes(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let w = r.width();
        let y = r.top();
        data_header(
            ui,
            r,
            "Процессы",
            &format!(
                "{} процессов  ·  {} групп",
                self.procs.len(),
                self.groups.len()
            ),
        );
        let mut reset = self.reset;
        if search(
            ui,
            rect(r.right() - 280., y + 15., 280., 34.),
            &mut self.search[0],
            "appsearch",
            "Найти процесс или PID",
        ) {
            reset = true
        }
        for (i, (l, ww, t)) in [(x, 130., "По группам"), (x + 138., 148., "Все процессы")]
            .into_iter()
            .enumerate()
        {
            if action(
                ui,
                rect(l, y + 66., ww, 32.),
                t,
                t,
                (self.group == (i == 0)) as u8,
            ) {
                self.group = i == 0;
                reset = true;
            }
        }
        let query = self.search[0].trim().to_lowercase();
        let grouped = self.group && query.parse::<u32>().is_err();
        let rows = if grouped { &self.groups } else { &self.procs };
        let mut rows: Vec<_> = rows
            .iter()
            .filter(|p| p.name.to_lowercase().contains(&query) || p.pid.to_string() == query)
            .collect();
        rows.sort_by(|a, b| {
            let cmp = match self.sort {
                0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                1 => {
                    if grouped {
                        a.count.cmp(&b.count)
                    } else {
                        a.pid.cmp(&b.pid)
                    }
                }
                2 => a.cpu.total_cmp(&b.cpu),
                _ => a.ram.total_cmp(&b.ram),
            };
            if self.sort == 2 && a.cpu.is_nan() != b.cpu.is_nan() {
                return a.cpu.is_nan().cmp(&b.cpu.is_nan());
            }
            (if self.rev { cmp.reverse() } else { cmp })
                .then(a.name.cmp(&b.name))
                .then(a.pid.cmp(&b.pid))
        });
        end(
            ui,
            r.right(),
            y + 81.,
            &format!(
                "ЦП   {}      /      ОЗУ   {}      /      Найдено   {}",
                percent(self.f.cpu),
                percent(self.f.ram()),
                rows.len()
            ),
            13.5,
            SUB,
            true,
        );
        let table = rect(x, y + 114., w, r.height() - 156.);
        panel(ui, table);
        let col = [
            x + 20.,
            x + w * 0.37,
            x + w * 0.51,
            x + w * 0.76,
            r.right() - 20.,
        ];
        for (i, title) in [
            "Имя процесса",
            if grouped {
                "Количество"
            } else {
                "PID"
            },
            "Процессор",
            "Память",
        ]
        .into_iter()
        .enumerate()
        {
            let resp = hit(
                ui,
                rect(col[i] - 4., table.top() + 2., col[i + 1] - col[i], 38.),
                ("sort", i),
            );
            let sel = self.sort == i;
            let colr = if sel {
                MINT
            } else if resp.hovered() {
                FG
            } else {
                SUB
            };
            let t = text(ui, col[i], table.top() + 21., title, 13., colr, true);
            if sel {
                ico(
                    ui,
                    t.right() + 15.,
                    t.center().y,
                    if self.rev { "\u{E74B}" } else { "\u{E74A}" },
                    11.,
                    colr,
                );
            }
            if resp.clicked() {
                self.rev = if sel { !self.rev } else { i != 0 };
                self.sort = i;
                reset = true;
            }
        }
        line(
            ui,
            x + 1.,
            table.top() + 42.,
            r.right() - 1.,
            table.top() + 42.,
            EDGE,
        );
        let region = rect(x + 1., table.top() + 43., w - 2., table.height() - 48.);
        if rows.is_empty() {
            center(
                ui,
                r.center().x,
                region.center().y,
                if self.procs.is_empty() {
                    "Получаем данные…"
                } else {
                    "Совпадений нет"
                },
                15.,
                MUTED,
                false,
            );
        }
        ui.scope_builder(UiBuilder::new().max_rect(region), |u| {
            u.set_clip_rect(region);
            let mut scroll = ScrollArea::vertical()
                .id_salt("procs")
                .auto_shrink([false, false]);
            if reset {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show_rows(u, 38., rows.len(), |ui, range| {
                for j in range {
                    let p = rows[j];
                    let (rr, res) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
                    let cy = rr.center().y;
                    if res.hovered() {
                        block(ui, rr, 0, ROW);
                    }
                    line(
                        ui,
                        x + 16.,
                        rr.bottom() - 1.,
                        r.right() - 16.,
                        rr.bottom() - 1.,
                        EDGE,
                    );
                    fit(
                        ui,
                        pos2(col[0], cy),
                        col[1] - col[0] - 18.,
                        &p.name,
                        14.,
                        FG,
                        true,
                    );
                    text(
                        ui,
                        col[1],
                        cy,
                        &if grouped { p.count } else { p.pid as usize }.to_string(),
                        13.5,
                        SUB,
                        false,
                    );
                    let cw = w * 0.145;
                    bar(ui, rect(col[2], cy - 3., cw, 6.), p.cpu / 100., MINT);
                    end(
                        ui,
                        col[3] - 38.,
                        cy,
                        &percent(p.cpu),
                        14.,
                        if p.cpu > 1. { MINT } else { SUB },
                        true,
                    );
                    bar(
                        ui,
                        rect(col[3], cy - 3., cw * 0.81, 6.),
                        p.ram / self.f.total,
                        PURPLE,
                    );
                    end(ui, r.right() - 26., cy, &memory(p.ram), 14., FG, false);
                }
            });
        });
        text(
            ui,
            x,
            r.bottom() - 21.,
            "Память показывает частный рабочий набор. Значения ЦП рассчитаны по всем потокам.",
            12.5,
            MUTED,
            false,
        );
        end(
            ui,
            r.right(),
            r.bottom() - 21.,
            if self.paused {
                "На паузе"
            } else {
                "Обновление каждые 2 с"
            },
            12.5,
            MUTED,
            false,
        );
    }
    fn toggle_pin(&mut self, name: String) {
        if let Some(i) = self.pins.iter().position(|v| v == &name) {
            self.pins.remove(i);
        } else {
            self.pins.push(name);
        }
        if !self.preview && std::fs::write(pins_path(), self.pins.join("\r\n")).is_err() {
            self.notify("Избранное сохранено только до закрытия Pulse.".into());
        }
    }
    pub fn services_ui(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let count = self.services.iter().filter(|s| s.running()).count();
        let managed = self.services.iter().filter(|s| s.managed()).count();
        data_header(
            ui,
            r,
            "Службы",
            &format!(
                "{} из {} работают   ·   {} доступны для управления",
                count,
                self.services.len(),
                managed
            ),
        );
        let mut reset = self.reset;
        if search(
            ui,
            rect(r.right() - 284., y + 15., 284., 34.),
            &mut self.search[1],
            "service-search",
            "Найти службу",
        ) {
            reset = true;
        }
        let mut xx = x;
        for (i, (label, width)) in [
            ("Все", 65.),
            ("Избранные", 116.),
            ("Работают", 106.),
            ("Остановлены", 130.),
            ("Управляемые", 139.),
        ]
        .into_iter()
        .enumerate()
        {
            if action(
                ui,
                rect(xx, y + 66., width, 32.),
                label,
                label,
                (self.filter == i) as u8,
            ) {
                self.filter = i;
                reset = true;
            }
            xx += width + 7.;
        }
        if action(
            ui,
            rect(r.right() - 109., y + 66., 109., 32.),
            "refresh",
            "Обновить",
            0,
        ) {
            let _ = self.refresh.send(());
            self.notify("Запрошено обновление служб.".into());
        }
        let q = self.search[1].trim().to_lowercase();
        let mut rows: Vec<_> = self
            .services
            .iter()
            .filter(|s| {
                let filter = match self.filter {
                    1 => self.pins.contains(&s.name),
                    2 => s.running(),
                    3 => s.state == "Stopped",
                    4 => s.managed(),
                    _ => true,
                };
                filter
                    && (q.is_empty()
                        || [s.display(), &s.name, &s.display_name]
                            .iter()
                            .any(|v| v.to_lowercase().contains(&q)))
            })
            .collect();
        rows.sort_by_key(|s| {
            self.pins
                .iter()
                .position(|n| n == &s.name)
                .unwrap_or(usize::MAX)
        });
        if !rows.iter().any(|s| s.name == self.selected) {
            self.selected = rows.first().map(|s| s.name.clone()).unwrap_or_default();
        }
        let lw = (w * 0.625).min(w - 358.);
        let table = rect(x, y + 114., lw, r.height() - 129.);
        panel(ui, table);
        let state = x + lw * 0.55;
        let mode = x + lw * 0.778;
        let ty = table.top() + 20.;
        header_cell(ui, x + 49., ty, &format!("Служба   ·   {}", rows.len()));
        header_cell(ui, state, ty, "Состояние");
        header_cell(ui, mode, ty, "Запуск");
        line(ui, x + 1., ty + 20., x + lw - 1., ty + 20., EDGE);
        let region = rect(x + 1., ty + 21., lw - 2., table.height() - 48.);
        let mut flip = None;
        if rows.is_empty() {
            center(
                ui,
                table.center().x,
                table.center().y,
                if self.services.is_empty() {
                    "Получаем службы…"
                } else {
                    "Службы не найдены"
                },
                14.,
                MUTED,
                false,
            );
        }
        ui.scope_builder(UiBuilder::new().max_rect(region), |u| {
            u.set_clip_rect(region);
            let mut scroll = ScrollArea::vertical()
                .id_salt("services")
                .auto_shrink([false, false]);
            if reset {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show_rows(u, 55., rows.len(), |ui, range| {
                for j in range {
                    let s = rows[j];
                    let (rr, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 55.), Sense::hover());
                    let cy = rr.center().y;
                    let select = hit(
                        ui,
                        rect(rr.left() + 42., rr.top(), rr.width() - 42., 55.),
                        ("svc", &s.name),
                    );
                    if select.clicked() {
                        self.selected = s.name.clone();
                    }
                    let active = self.selected == s.name;
                    if active || select.hovered() {
                        block(ui, rr, 0, if active { TEAL } else { ROW });
                    }
                    if active {
                        block(ui, rect(rr.left(), rr.top() + 5., 3., 45.), 1, MINT);
                    }
                    let pin = hit(ui, rect(x + 5., cy - 18., 35., 36.), ("pin", &s.name));
                    let fav = self.pins.contains(&s.name);
                    ico(
                        ui,
                        x + 23.,
                        cy,
                        if fav { "\u{E735}" } else { "\u{E734}" },
                        15.,
                        if fav || pin.hovered() { AMBER } else { MUTED },
                    );
                    if pin.clicked() {
                        flip = Some(s.name.clone());
                    }
                    pin.on_hover_text(if fav {
                        "Убрать из избранного"
                    } else {
                        "Добавить в избранное"
                    });
                    fit(
                        ui,
                        pos2(x + 49., cy - 10.),
                        state - x - 65.,
                        s.display(),
                        14.,
                        FG,
                        true,
                    );
                    fit(
                        ui,
                        pos2(x + 49., cy + 10.),
                        state - x - 65.,
                        &s.name,
                        12.,
                        MUTED,
                        false,
                    );
                    let c = if s.running() {
                        MINT
                    } else if s.state == "Stopped" {
                        MUTED
                    } else {
                        AMBER
                    };
                    dot(ui, state + 3., cy, 3., c);
                    fit(
                        ui,
                        pos2(state + 15., cy),
                        mode - state - 19.,
                        s.state_ru(),
                        13.,
                        c,
                        false,
                    );
                    fit(
                        ui,
                        pos2(mode, cy),
                        x + lw - mode - 15.,
                        s.mode(),
                        13.,
                        SUB,
                        false,
                    );
                    line(
                        ui,
                        x + 12.,
                        rr.bottom() - 1.,
                        x + lw - 12.,
                        rr.bottom() - 1.,
                        EDGE,
                    );
                }
            });
        });
        let picked = rows.into_iter().find(|s| s.name == self.selected).cloned();
        if let Some(name) = flip {
            self.toggle_pin(name);
        }
        let detail = rect(x + lw + 14., table.top(), w - lw - 14., table.height());
        panel(ui, detail);
        if let Some(s) = picked {
            self.service_panel(ui, detail, &s)
        }
    }
    fn service_panel(&mut self, ui: &mut Ui, r: Rect, s: &Service) {
        let l = r.left() + 19.;
        let y = r.top();
        let width = r.width() - 38.;
        let right = l + width;
        let small = r.height() < 490.;
        let col = if s.running() { MINT } else { MUTED };
        pill(ui, right, y + 26., s.state_ru(), col);
        text(
            ui,
            l,
            y + 26.,
            if s.managed() {
                "Управление"
            } else {
                "Сведения"
            },
            14.,
            SUB,
            true,
        );
        fit(ui, pos2(l, y + 64.), width, s.display(), 18., FG, true);
        fit(ui, pos2(l, y + 90.), width, &s.name, 13., MUTED, false);
        let p = self.procs.iter().find(|p| p.pid == s.process_id);
        let shared = s.process_id != 0
            && self
                .services
                .iter()
                .filter(|a| a.process_id == s.process_id)
                .count()
                > 1;
        let cpu = if self.paused {
            "—".into()
        } else {
            p.map(|v| percent(v.cpu)).unwrap_or_else(|| "—".into())
        };
        let ram = if self.paused {
            "—".into()
        } else {
            p.map(|v| memory(v.ram)).unwrap_or_else(|| "—".into())
        };
        let pid = if s.process_id == 0 {
            "—".into()
        } else {
            s.process_id.to_string()
        };
        let stats_y = y + 115.;
        block(ui, rect(l, stats_y, width, 64.), 6, BG);
        for (i, (label, val)) in [("PID", pid), ("ЦП", cpu), ("Память", ram)]
            .into_iter()
            .enumerate()
        {
            let x = l + 13. + (width - 8.) * i as f32 / 3.;
            text(ui, x, stats_y + 17., label, 12., MUTED, false);
            text(ui, x, stats_y + 41., &val, 15., FG, true);
        }
        let mut yy = stats_y + 76.;
        if shared {
            fit(
                ui,
                pos2(l, yy + 4.),
                width,
                "Показатели относятся ко всему процессу.",
                12.,
                AMBER,
                false,
            );
            yy += 21.;
        }
        let controls_y = r.bottom()
            - if s.managed() {
                if small {
                    150.
                } else {
                    170.
                }
            } else {
                118.
            };
        if controls_y - yy > 28. {
            let h = multi(
                ui,
                pos2(l, yy),
                width,
                s.desc(),
                13.,
                SUB,
                (((controls_y - yy - 12.) / 19.) as usize).clamp(1, 6),
            );
            yy += h + 16.;
        }
        if controls_y - yy > 47. && !s.exe().is_empty() {
            text(ui, l, yy + 5., "Исполняемый файл", 12., MUTED, false);
            fit(ui, pos2(l, yy + 28.), width, s.exe(), 12.5, FG, false);
            ui.interact(
                rect(l, yy + 15., width, 27.),
                Id::new("exe"),
                Sense::hover(),
            )
            .on_hover_text(s.exe());
        }
        line(ui, l, controls_y, right, controls_y, EDGE);
        if self.busy {
            text(
                ui,
                l,
                controls_y + 29.,
                "Ожидание ответа Windows…",
                13.,
                AMBER,
                true,
            );
            return;
        }
        let entry = controls_y + if small { 17. } else { 22. };
        if s.managed() {
            text(ui, l, entry, "Запуск", 13., SUB, false);
            end(ui, right, entry, s.mode(), 13., FG, true);
            let ops = if s.running() {
                vec![Op::Stop, Op::Restart]
            } else {
                vec![Op::Start]
            };
            let active: Vec<_> = ops.into_iter().filter(|op| s.permits(*op)).collect();
            let ww =
                (width - 8. * (active.len().saturating_sub(1)) as f32) / active.len().max(1) as f32;
            for (i, op) in active.iter().enumerate() {
                if action(
                    ui,
                    rect(l + i as f32 * (ww + 8.), entry + 20., ww, 34.),
                    op.arg(),
                    op.label(),
                    if *op == Op::Start { 2 } else { 0 },
                ) {
                    self.pending = Some((s.clone(), *op));
                }
            }
            if active.is_empty() {
                fit(
                    ui,
                    pos2(l, entry + 36.),
                    width,
                    "Изменение состояния недоступно",
                    13.,
                    MUTED,
                    false,
                );
            }
            let op = if s.start_mode == "Auto" {
                Op::Manual
            } else {
                Op::Auto
            };
            if s.permits(op)
                && action(
                    ui,
                    rect(l, entry + 62., width, 34.),
                    op.arg(),
                    op.label(),
                    1,
                )
            {
                self.pending = Some((s.clone(), op));
            }
            text(
                ui,
                l,
                r.bottom() - 19.,
                "Изменения требуют подтверждения Windows.",
                12.,
                MUTED,
                false,
            );
        } else {
            multi(
                ui,
                pos2(l, entry - 7.),
                width,
                "В Pulse эта служба доступна только для просмотра. Управление доступно в Windows.",
                13.,
                SUB,
                3,
            );
            if action(
                ui,
                rect(l, r.bottom() - 51., width, 34.),
                "msc",
                "Открыть службы Windows",
                0,
            ) {
                let sys = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
                let mmc = std::path::Path::new(&sys).join("System32");
                if std::process::Command::new(mmc.join("mmc.exe"))
                    .arg(mmc.join("services.msc"))
                    .spawn()
                    .is_err()
                {
                    self.notify("Не удалось открыть список служб Windows.".into());
                }
            }
        }
    }
    pub fn confirm(&mut self, ctx: &Context) {
        let Some((s, op)) = self.pending.clone() else {
            return;
        };
        let response = egui::Modal::new(Id::new("confirm")).show(ctx, |ui| {
            ui.set_width(440.);
            ui.add_space(12.);
            let (r, _) = ui.allocate_exact_size(vec2(440., 235.), Sense::hover());
            let l = r.left() + 17.;
            let y = r.top();
            let w = r.width() - 34.;
            text(ui, l, y + 12., &format!("{}?", op.label()), 20., FG, true);
            fit(ui, pos2(l, y + 49.), w, s.display(), 16., MINT, true);
            fit(ui, pos2(l, y + 71.), w, &s.name, 13., MUTED, false);
            multi(ui, pos2(l, y + 94.), w, op.warn(), 14., SUB, 4);
            let cancel = action(ui, rect(l, y + 182., 130., 37.), "no", "Отмена", 0);
            let yes = action(
                ui,
                rect(l + 140., y + 182., w - 140., 37.),
                "yes",
                "Подтвердить в Windows",
                2,
            );
            if cancel {
                self.pending = None;
            }
            if yes && !self.preview {
                self.pending = None;
                self.busy = true;
                let tx = self.tx.clone();
                let ctx = ctx.clone();
                thread::spawn(move || {
                    let msg = request(&s, op);
                    let _ = tx.send(Message::Result(msg));
                    ctx.request_repaint();
                });
            }
        });
        if response.should_close() {
            self.pending = None;
        }
    }
}
