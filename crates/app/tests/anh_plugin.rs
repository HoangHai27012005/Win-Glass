//! Dựng ảnh ba plugin kèm sẵn (`npm`, `crates-io`, `coin`) trên thanh và trong thẻ để soi bằng mắt.
//!
//! Đặt biến môi trường `RA` là một thư mục thì ảnh PNG được ghi vào đó.

use std::collections::BTreeMap;

use pilune::view::{self, Cluster, Cx};
use pilune_core::app::App;
use pilune_core::data::{Clock, Unix};
use pilune_core::msg::{Action, Card};
use pilune_core::plugin::{IconRef, Now, Spec};
use pilune_core::sample;
use pilune_core::widget::{Glyph, Plugin, PluginState, intern};
use pilune_platform::plugins::BUNDLED;
use pilune_ui::node::{Kind, Node};
use pilune_ui::{Ink, Laid, layout, paint, sample_pic, save_png};

const NOW_UNIX: Unix = 1_798_192_800; // 2026-12-25 10:00:00 UTC
const NOW: Now = Now { unix: NOW_UNIX, tz: 7 * 3_600 };

fn bundled_spec(id: &str) -> Spec {
    let (_, src) = BUNDLED.iter().find(|(name, _)| *name == id).unwrap_or_else(|| panic!("thiếu plugin {id}"));
    Spec::parse(id, src).unwrap_or_else(|e| panic!("lỗi đọc {id}: {e}"))
}

fn npm_tuan_json() -> String {
    let counts = [
        2_810_000, 2_950_000, 3_120_000, 3_240_000, 3_090_000, 1_920_000, 1_780_000,
        3_150_000, 3_320_000, 3_480_000, 3_510_000, 3_290_000, 2_040_000, 1_890_000,
        3_410_000, 3_620_000, 3_750_000, 3_690_000, 3_450_000, 2_180_000, 2_010_000,
        3_580_000, 3_810_000, 3_940_000, 4_020_000, 3_790_000, 2_310_000, 2_190_000,
        3_860_000, 4_120_000,
    ];
    let rows: Vec<String> = counts
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            let day = if i < 5 { format!("2026-11-{}", 26 + i) } else { format!("2026-12-{:02}", i - 4) };
            format!(r#"{{"day":"{day}","downloads":{n}}}"#)
        })
        .collect();
    format!(r#"{{"package":"react","downloads":[{}]}}"#, rows.join(","))
}

const NPM_GOI_JSON: &str = r#"{
  "name": "react",
  "version": "19.1.0",
  "description": "React is a JavaScript library for building user interfaces."
}"#;

const CRATES_JSON: &str = r#"{
  "crate": {
    "id": "serde",
    "name": "serde",
    "description": "A generic serialization/deserialization framework",
    "downloads": 438200000,
    "recent_downloads": 46800000,
    "newest_version": "1.0.219",
    "updated_at": "2026-12-25T07:15:00Z"
  },
  "versions": [
    { "num": "1.0.219", "created_at": "2026-12-20T10:00:00Z", "downloads": 8420000 },
    { "num": "1.0.218", "created_at": "2026-11-28T09:00:00Z", "downloads": 11300000 },
    { "num": "1.0.217", "created_at": "2026-11-04T08:00:00Z", "downloads": 14750000 },
    { "num": "1.0.216", "created_at": "2026-10-15T12:00:00Z", "downloads": 9610000 },
    { "num": "1.0.215", "created_at": "2026-09-22T12:00:00Z", "downloads": 7120000 }
  ]
}"#;

fn wave_json(base: f64, slope: f64, amp: f64, freq: f64, cos: bool) -> String {
    let pts: Vec<String> = (0..28)
        .map(|i| {
            let phase = i as f64 * freq;
            let osc = if cos { phase.cos() } else { phase.sin() };
            format!("{:.2}", base + i as f64 * slope + osc * amp)
        })
        .collect();
    format!("[{}]", pts.join(","))
}

fn coin_json() -> String {
    let btc = wave_json(92_400.0, 145.0, 980.0, 0.65, false);
    let eth = wave_json(3_520.0, -4.0, 48.0, 0.8, true);
    let sol = wave_json(176.0, 0.55, 4.2, 0.5, false);
    format!(
        r#"[
  {{
    "id": "bitcoin",
    "symbol": "btc",
    "name": "Bitcoin",
    "current_price": 96420.0,
    "price_change_percentage_24h": 2.45,
    "high_24h": 97250.0,
    "low_24h": 93800.0,
    "market_cap": 1910000000000,
    "sparkline_in_7d": {{ "price": {btc} }}
  }},
  {{
    "id": "ethereum",
    "symbol": "eth",
    "name": "Ethereum",
    "current_price": 3412.0,
    "price_change_percentage_24h": -0.82,
    "high_24h": 3510.0,
    "low_24h": 3360.0,
    "market_cap": 411000000000,
    "sparkline_in_7d": {{ "price": {eth} }}
  }},
  {{
    "id": "solana",
    "symbol": "sol",
    "name": "Solana",
    "current_price": 189.40,
    "price_change_percentage_24h": 4.18,
    "high_24h": 192.0,
    "low_24h": 179.5,
    "market_cap": 91200000000,
    "sparkline_in_7d": {{ "price": {sol} }}
  }}
]"#
    )
}

fn make_plugin(id: &str, entries: &[(&str, &str)], state: PluginState) -> Plugin {
    let spec = bundled_spec(id);
    let cfg = BTreeMap::new();
    let (fields, _) = spec.effective_fields(&cfg, &BTreeMap::new());
    let icon = match spec.icon_ref() {
        IconRef::Builtin(name) => Some(Glyph::Icon(intern(name))),
        _ => None,
    };
    let face = if matches!(state, PluginState::Ok(_)) {
        spec.render_json(entries, &cfg, NOW).unwrap()
    } else {
        Default::default()
    };
    Plugin {
        id: intern(id),
        name: spec.name.clone(),
        about: spec.about.clone(),
        group: spec.group.clone(),
        icon,
        bundled: true,
        hosts: spec.hosts(&cfg),
        command: spec.command_display(),
        fields,
        login: None,
        key_page: spec.key_page.clone(),
        help: spec.help.clone(),
        state,
        face,
    }
}

fn app(ink: &Ink) -> App {
    let mut app = sample::app(&|name| sample_pic(ink, name));
    app.clock = Clock { unix: NOW_UNIX, year: 2026, month: 12, day: 25, weekday: 4, hour: 17, minute: 0 };
    app.clock_at = 0;
    let npm_tuan = npm_tuan_json();
    let coin = coin_json();
    app.widgets.plugins.push(make_plugin(
        "npm",
        &[("tuan", &npm_tuan), ("goi", NPM_GOI_JSON)],
        PluginState::Ok(NOW_UNIX - 120),
    ));
    app.widgets.plugins.push(make_plugin(
        "crates-io",
        &[("crate", CRATES_JSON)],
        PluginState::Ok(NOW_UNIX - 300),
    ));
    app.widgets.plugins.push(make_plugin(
        "coin",
        &[("gia", &coin)],
        PluginState::Ok(NOW_UNIX - 60),
    ));
    app
}

fn walk(n: &Node<Action>, l: &Laid, f: &mut impl FnMut(&Node<Action>, &Laid)) {
    f(n, l);
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        k.iter().zip(&l.kids).for_each(|(c, l)| walk(c, l, f));
    }
}

fn look(name: &str, ink: &Ink, n: &Node<Action>) -> Laid {
    let laid = layout(ink, n, 1200.0, 3000.0);
    let bmp = paint(ink, n, &laid, 1.0);
    assert!(bmp.px.iter().any(|&v| v != 0), "{name}: ảnh trống hoàn toàn");
    if let Ok(dir) = std::env::var("RA") {
        std::fs::create_dir_all(&dir).unwrap();
        save_png(&bmp, &std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
    walk(n, &laid, &mut |n, l| {
        assert!(l.rect.x + l.rect.w <= laid.rect.w + 0.5, "{name}: {:?} thò ra ngoài {:?}", n.label, l.rect);
        if !n.on.is_empty() && n.label.is_some() {
            assert!(l.rect.w >= 28.0 && l.rect.h >= 28.0, "{name}: vùng bấm {:?} nhỏ {:?}", n.label, l.rect);
        }
    });
    laid
}

#[test]
fn bundled_plugins_render_chips_and_cards_cleanly() {
    let ink = Ink::new().unwrap();
    let app = app(&ink);
    let cx = Cx::new(&app, 0, &ink);
    for id in ["npm", "crates-io", "coin"] {
        let wid = intern(id);
        let card = view::card(&cx, &Card::Widget(wid));
        let laid = look(&format!("the-plugin-{id}"), &ink, &card);
        assert_eq!(laid.rect.w, 380.0, "{id}");
        assert!(laid.rect.h > 180.0, "{id}: thẻ quá thấp {:?}", laid.rect);

        let chip = view::cluster(&cx, Cluster::Widget(wid));
        let chip_laid = look(&format!("cum-plugin-{id}"), &ink, &chip);
        assert!(chip_laid.rect.w > 60.0, "{id}: cụm quá hẹp {:?}", chip_laid.rect);
    }
}

#[test]
fn plugin_setup_and_failed_states_draw_cleanly_with_builtin_icon() {
    let ink = Ink::new().unwrap();
    let mut app = sample::app(&|name| sample_pic(&ink, name));
    app.clock = Clock { unix: NOW_UNIX, year: 2026, month: 12, day: 25, weekday: 4, hour: 17, minute: 0 };
    app.widgets.plugins.push(make_plugin("npm", &[], PluginState::NeedsSetup));
    let coin = coin_json();
    let mut failed = make_plugin("coin", &[("gia", &coin)], PluginState::Ok(NOW_UNIX - 60));
    failed.state = PluginState::Failed("vượt giới hạn gọi API (HTTP 429)".into());
    app.widgets.plugins.push(failed);
    let cx = Cx::new(&app, 0, &ink);
    look("cum-plugin-npm-setup", &ink, &view::cluster(&cx, Cluster::Widget(intern("npm"))));
    look("the-plugin-npm-setup", &ink, &view::card(&cx, &Card::Widget(intern("npm"))));
    look("the-plugin-coin-loi", &ink, &view::card(&cx, &Card::Widget(intern("coin"))));
}

#[test]
fn account_settings() {
    use pilune_core::settings::{Settings, Tab};
    use pilune_core::widget::LoginState;
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    for (name, state, key) in [
        ("chua", LoginState::Ready, false),
        ("cho", LoginState::Waiting, false),
        ("xong", LoginState::Connected, false),
        ("khoa", LoginState::Ready, true),
    ] {
        let mut dub = make_plugin("dub", &[], PluginState::Off);
        dub.login = Some(("khoa".into(), state));
        app.widgets.plugins = vec![dub];
        let s = Settings { tab: Tab::Plugins, plugin: Some("dub"), show_key: key, ..Settings::default() };
        let frame = pilune::frames::settings(&Cx::new(&app, 0, &ink), &s);
        let laid = look(&format!("dub-{name}"), &ink, &frame.content.fill(frame.fill));
        assert_eq!((laid.rect.w, laid.rect.h), view::settings::SIZE);
    }
}
