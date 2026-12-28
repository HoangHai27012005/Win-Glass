//! Tách riêng vì cờ ngôn ngữ dùng chung cả tiến trình.
use pilune::view::{self, Cx};
use pilune_core::{
    app::App,
    bluetooth::{Failure, Pending, Prompt, Step},
    data::{BtDevice, DeviceKind, Secret},
    lang,
    msg::{Action, ControlPage},
    sample, t,
    widget::machine::DeviceBattery,
};
use pilune_ui::{
    Ink, Laid, layout,
    node::{Kind, Node},
    paint, sample_pic, save_png,
};

fn check(node: &Node<Action>, laid: &Laid, words: &mut Vec<String>) {
    let r = laid.rect;
    assert!(r.x >= -0.5 && r.x + r.w <= 380.5, "{r:?}");
    if !node.on.is_empty() {
        assert!(r.w >= 27.99 && r.h >= 27.99 && node.label.as_ref().is_some_and(|v| !v.is_empty()), "{r:?}");
    }
    match &node.kind {
        Kind::Text(s, _) => words.push(s.clone()),
        Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) => {
            for (child, layout) in k.iter().zip(&laid.kids) {
                check(child, layout, words);
            }
        }
        _ => {}
    }
}

#[test]
fn batteries_and_bluetooth_in_both_languages() {
    let ink = Ink::new().unwrap();
    let pic = |s: &str| sample_pic(&ink, s);
    for en in [false, true] {
        lang::set_english(en);
        let draw = |app: &App, page, name: &str| {
            let node = view::control(&Cx::new(app, 0, &ink), page);
            let laid = layout(&ink, &node, 440.0, f32::INFINITY);
            let mut words = vec![];
            check(&node, &laid, &mut words);
            assert!(pilune_ui::covered(&node, &laid).is_empty(), "{name}");
            let bitmap = paint(&ink, &node, &laid, 1.5);
            assert_eq!(bitmap.w, 570);
            assert!(!format!("{node:?}").contains("094326"));
            if let Some(dir) = std::env::var_os("PILUNE_PIN_PNG") {
                let tag = if en { "en" } else { "vi" };
                std::fs::create_dir_all(&dir).unwrap();
                let path = std::path::Path::new(&dir).join(format!("{tag}-{name}.png"));
                save_png(&bitmap, &path).unwrap();
            }
            words
        };
        let mut app = sample::control(&pic, ControlPage::Main);
        let keyboard = t!("Bàn phím", "Keyboard");
        app.widgets.machine.receiver_batteries = Some(vec![
            DeviceBattery {
                id: "hid:1".into(),
                name: keyboard.into(),
                kind: DeviceKind::Keyboard,
                percent: Some(67),
                level: None,
                charging: true,
            },
            DeviceBattery {
                id: "pad:1".into(),
                name: t!("Tay cầm", "Controller").into(),
                kind: DeviceKind::Gamepad,
                percent: None,
                level: None,
                charging: false,
            },
        ]);
        assert!(draw(&app, ControlPage::Main, "laptop-4").contains(&"+2".to_owned()));
        let details = draw(&app, ControlPage::Batteries, "list");
        assert!(details.contains(&keyboard.to_owned()));
        assert!(details.contains(&t!("Không báo pin", "No battery data").to_owned()));
        app.battery = None;
        app.widgets.machine.receiver_batteries = None;
        let title = t!("Pin thiết bị", "Devices");
        for n in [2, 1, 0] {
            app.widgets.machine.bt_batteries.as_mut().unwrap().truncate(n);
            app.control.devices.truncate(n);
            let words = draw(&app, ControlPage::Main, &format!("pc-{n}"));
            assert_eq!(words.contains(&title.to_owned()), n != 0);
            assert!(!words.contains(&t!("Đang sạc", "Charging").to_owned()));
        }
        let mut app = sample::control(&pic, ControlPage::Bluetooth);
        let device = BtDevice {
            id: "new".into(),
            name: keyboard.into(),
            connected: false,
            kind: DeviceKind::Keyboard,
            battery: None,
        };
        app.control.bt.nearby.push(device.clone());
        let words = draw(&app, ControlPage::Bluetooth, "scan");
        for want in [
            t!("Của bạn", "Your devices"),
            t!("Thiết bị khác", "Other devices"),
            t!("Ghép", "Pair"),
            t!("Quên", "Forget"),
        ] {
            assert!(words.contains(&want.to_owned()));
        }
        for (name, step) in [
            ("compare-code", Step::Ask(Prompt::Compare(Secret("094326".into())))),
            ("enter-code", Step::Ask(Prompt::Enter(Secret::default()))),
            ("show-code", Step::TypingOnDevice(Secret("094326".into()))),
            ("quen", Step::ConfirmForget),
        ] {
            app.control.bt.pending = Some(Pending { device: device.clone(), step, until: 60_000 });
            draw(&app, ControlPage::Bluetooth, name);
        }
        app.control.bt.pending = None;
        app.control.bt.error = Some(Failure::Rejected);
        draw(&app, ControlPage::Bluetooth, "error");
    }
}
