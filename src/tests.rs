use super::*;
fn frame(app: &mut Pulse, ctx: &Context, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(rect(0., 0., 1200., 832.)),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.render(ctx));
}
fn click(app: &mut Pulse, ctx: &Context, x: f32, y: f32) {
    let pos = pos2(x, y);
    frame(app, ctx, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    frame(app, ctx, vec![]);
}
fn ui() -> (Pulse, Context) {
    let ctx = Context::default();
    setup(&ctx);
    let (mut p, _) = Pulse::blank(true);
    sample::load(&mut p);
    frame(&mut p, &ctx, vec![]);
    (p, ctx)
}
#[test]
fn overview_range_tabs_and_pause() {
    let (mut p, c) = ui();
    click(&mut p, &c, 1142., 88.);
    assert_eq!(p.range, 2);
    click(&mut p, &c, 974., 24.);
    assert!(p.paused);
    click(&mut p, &c, 974., 24.);
    assert!(!p.paused);
    click(&mut p, &c, 372., 25.);
    assert_eq!(p.tab, 1);
    click(&mut p, &c, 503., 25.);
    assert_eq!(p.tab, 2);
    click(&mut p, &c, 603., 25.);
    assert_eq!(p.tab, 3);
    click(&mut p, &c, 206., 25.);
    assert_eq!(p.tab, 0);
}
#[test]
fn service_details_and_cancel() {
    let (mut p, c) = ui();
    click(&mut p, &c, 814., 657.);
    assert_eq!(p.tab, 3);
    assert_eq!(p.selected, "Steam Client Service");
    click(&mut p, &c, 901., 674.);
    assert_eq!(p.pending.as_ref().map(|t| t.1), Some(Op::Stop));
    frame(
        &mut p,
        &c,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(p.pending.is_none());
    assert!(!p.busy);
    click(&mut p, &c, 529., 137.);
    assert_eq!(p.filter, 4);
    click(&mut p, &c, 42., 238.);
    assert!(!p.pins.iter().any(|v| v == "PostgreSQL"));
}
#[test]
fn process_controls() {
    let (mut p, c) = ui();
    click(&mut p, &c, 505., 24.);
    click(&mut p, &c, 229., 138.);
    assert!(!p.group);
    click(&mut p, &c, 930., 192.);
    assert_eq!(p.sort, 3);
    assert!(p.rev);
    click(&mut p, &c, 930., 192.);
    assert!(!p.rev);
    click(&mut p, &c, 1030., 88.);
    frame(&mut p, &c, vec![Event::Text("browser".into())]);
    assert_eq!(&p.search[0], "browser");
    click(&mut p, &c, 1164., 89.);
    assert!(p.search[0].is_empty());
}
#[test]
fn history_and_pause() {
    let (mut p, _) = Pulse::blank(true);
    let mut old = Sample::default();
    old.time -= Duration::from_secs(930);
    p.tx.send(Message::Frame(Box::new(old))).unwrap();
    p.tx.send(Message::Frame(Box::default())).unwrap();
    p.update_data();
    assert_eq!(p.hist.len(), 1);
    p.paused = true;
    p.tx.send(Message::Frame(Box::default())).unwrap();
    p.update_data();
    assert_eq!(p.hist.len(), 1);
}
#[test]
fn format_missing_and_sizes() {
    assert_eq!(style::gb(f64::NAN), "—");
    assert_eq!(rate(0.), "0 Б/с");
    assert_eq!(rate(sensors::MB), "1,0 МБ/с");
    assert_eq!(pair(9. * sensors::GB, 12. * sensors::GB), "9,0 / 12,0 ГБ");
}
