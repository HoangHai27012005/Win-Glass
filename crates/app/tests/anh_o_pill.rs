//! Các ô trong bảng chính theo ý người dùng, và trang Pill để sắp xếp chúng.
//!
//! Đặt biến môi trường `RA` là một thư mục thì ảnh PNG được ghi vào đó để soi bằng mắt.

use std::collections::HashMap;

use pilune::view::{self, Cx};
use pilune_core::app::App;
use pilune_core::msg::{Action, Card, Msg, Page, Place, Sorted};
use pilune_core::sample;
use pilune_core::settings::{Do, Tab, code};
use pilune_core::widget::{ALL, intern};
use pilune_ui::hit;
use pilune_ui::node::{Gesture, Kind, Node};
use pilune_ui::{Ink, Laid, RectF, layout, paint, sample_pic, save_png};

fn walk(n: &Node<Action>, l: &Laid, f: &mut impl FnMut(&Node<Action>, RectF)) {
    f(n, l.rect);
    if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
        k.iter().zip(&l.kids).for_each(|(c, l)| walk(c, l, f));
    }
}

fn draw(name: &str, ink: &Ink, n: &Node<Action>) -> Laid {
    let laid = layout(ink, n, 1200.0, 1000.0);
    if let Ok(dir) = std::env::var("RA") {
        save_png(&paint(ink, n, &laid, 1.0), &std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
    laid
}

/// Các ô kéo được, theo thứ tự trên màn hình.
fn tiles(n: &Node<Action>, laid: &Laid) -> Vec<(u64, RectF)> {
    let mut out = vec![];
    walk(n, laid, &mut |n, r| out.extend(n.sort.as_ref().filter(|s| s.make.is_some()).map(|s| (s.id, r))));
    out
}

fn labels(n: &Node<Action>, laid: &Laid) -> Vec<String> {
    let mut out = vec![];
    walk(n, laid, &mut |n, r| {
        if n.on.iter().any(|(g, _)| *g == Gesture::Click) {
            assert!(r.w >= 28.0 && r.h >= 28.0, "vùng bấm {:?} nhỏ {r:?}", n.label);
        }
        out.extend(n.label.clone());
    });
    out
}

fn app(ink: &Ink) -> App {
    let mut app = sample::coding(&|name| sample_pic(ink, name));
    app.config.thanh.phai = vec!["ung_dung".into(), "github".into()];
    app
}

fn home(name: &str, ink: &Ink, app: &App) -> (Vec<(u64, RectF)>, Vec<String>, f32) {
    let n = view::panel(&Cx::new(app, 0, ink), Page::Home);
    let laid = draw(name, ink, &n);
    (tiles(&n, &laid), labels(&n, &laid), laid.rect.h)
}

fn page(name: &str, ink: &Ink, app: &App) -> (Vec<(u64, RectF)>, Vec<String>) {
    let n = view::settings::settings(&Cx::new(app, 0, ink), app.settings.as_ref().unwrap());
    let laid = draw(name, ink, &n);
    (tiles(&n, &laid), labels(&n, &laid))
}

fn run(app: &mut App, what: Do) {
    app.on(app.now + 10, Msg::Do(0, Action::Settings(what)));
}

#[test]
fn the_panel_shows_exactly_the_tiles_the_user_chose_in_that_order() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    app.config.pill.o = ["viec", "agent", "may_tinh", "github", "mang", "gio_the_gioi", "o_dia"].map(String::from).into();
    let (shown, names, _) = home("o-pill-tu-chon", &ink, &app);
    let ids: Vec<u64> = ["viec", "agent", "may_tinh", "github", "mang", "gio_the_gioi", "o_dia"].map(code).into();
    assert_eq!(shown.iter().map(|t| t.0).collect::<Vec<_>>(), ids);
    let wide = |i: usize| shown[i].1.w > 380.0;
    assert_eq!([0, 1, 2, 3, 4, 5, 6].map(wide), [true, true, false, false, false, false, true], "ô lẻ đôi giãn hết hàng");
    assert!(names.contains(&"Máy tính".to_string()) && !names.contains(&"Thông báo".to_string()));

    // Tiện ích không có trang riêng trong pill thì mở thẻ của nó.
    let n = view::panel(&Cx::new(&app, 0, &ink), Page::Home);
    let laid = layout(&ink, &n, 500.0, 1000.0);
    let mut opens = vec![];
    walk(&n, &laid, &mut |n, _| opens.extend(n.on.iter().map(|x| x.1.clone())));
    assert!(opens.contains(&Action::Open(Place::Card(Card::Widget(intern("mang"))))));
    assert!(opens.contains(&Action::Open(Place::Panel(Page::Todos))));

    // Đang kéo: ô mờ đi ở chỗ mới, kéo hẳn ra ngoài thì các ô còn lại khép lại.
    run(&mut app, Do::TileSort { id: code("mang"), step: Sorted::Start });
    run(&mut app, Do::TileSort { id: code("mang"), step: Sorted::Near(code("viec"), false) });
    let (shown, _, _) = home("o-pill-dang-keo", &ink, &app);
    assert_eq!(shown[0].0, code("mang"));
    run(&mut app, Do::TileSort { id: code("mang"), step: Sorted::Away });
    let (shown, _, _) = home("o-pill-keo-ra", &ink, &app);
    assert_eq!(shown.len(), 6);

    app.config.pill.o.clear();
    let (shown, names, _) = home("o-pill-trong", &ink, &app);
    assert!(shown.is_empty() && names.contains(&"Thêm ô vào pill".to_string()));
}

#[test]
fn the_pill_page_arranges_tiles_and_the_store_leaves_them_out() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    run(&mut app, Do::Open(Tab::Pill));
    let (shown, names) = page("cai-pill", &ink, &app);
    assert_eq!(shown.iter().map(|t| t.0).collect::<Vec<_>>(), app.tiles().iter().map(|id| code(id)).collect::<Vec<_>>());
    for id in app.spare_tiles() {
        let add = format!("Thêm {} vào pill", app.cluster_name(id));
        let listed = app.widgets.plugins.iter().find(|p| p.id == id).is_none_or(|p| !p.bundled);
        assert_eq!(names.contains(&add), listed || app.side_of(id).is_some(), "{add}");
    }

    run(&mut app, Do::Pick(Some(intern("viec"))));
    let (_, names) = page("cai-pill-chon", &ink, &app);
    assert!(names.contains(&"Hiện trên thanh".to_string()) && names.contains(&"Bỏ khỏi pill".to_string()));
    // Agent chỉ có trong pill nên không mời đặt lên thanh.
    run(&mut app, Do::Pick(Some(intern("agent"))));
    assert!(!page("cai-pill-agent", &ink, &app).1.contains(&"Hiện trên thanh".to_string()));

    run(&mut app, Do::Open(Tab::Bar));
    let store = |app: &App, name: &str| {
        let (_, names) = page(name, &ink, app);
        ALL.iter().filter(|i| names.contains(&format!("Đặt {} lên thanh", i.name))).map(|i| i.id).collect::<Vec<_>>()
    };
    let list = store(&app, "cai-kho-tien-ich");
    assert!(list.contains(&"mang"));
    assert!(app.tiles().iter().all(|id| !list.contains(id)), "{list:?}");
    // Bỏ khỏi pill thì nó trở lại kho.
    run(&mut app, Do::Tile(intern("viec"), false));
    assert!(store(&app, "cai-kho-sau-khi-bo").contains(&"viec"));

    // Tìm thì vẫn thấy, và dẫn sang trang Pill.
    run(&mut app, Do::Query("hẹn giờ".into()));
    let (_, names) = page("cai-kho-tim", &ink, &app);
    assert!(names.contains(&"Hẹn giờ trong pill".to_string()), "{names:?}");
}

/// Cuộn trang Thanh và tiện ích thì chỉ danh sách tiện ích chạy, tên kho, ô tìm và các nhóm đứng yên.
#[test]
fn the_store_heading_stays_put_and_bar_placement_lives_in_look() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    let scrolled = |app: &App, name: &str| {
        let n = view::settings::settings(&Cx::new(app, 0, &ink), app.settings.as_ref().unwrap());
        let laid = draw(name, &ink, &n);
        let (mut all, mut inside) = (vec![], vec![]);
        let text = |n: &Node<Action>, out: &mut Vec<String>| {
            if let Kind::Text(t, _) = &n.kind {
                out.push(t.clone());
            }
            out.extend(n.label.clone());
        };
        walk(&n, &laid, &mut |n, _| text(n, &mut all));
        fn scrolls<'a>(n: &'a Node<Action>, l: &'a Laid, out: &mut Vec<(&'a Node<Action>, &'a Laid)>) {
            if n.scroll {
                out.push((n, l));
            } else if let Kind::Row(k) | Kind::Col(k) | Kind::Stack(k) = &n.kind {
                k.iter().zip(&l.kids).for_each(|(c, l)| scrolls(c, l, out));
            }
        }
        let mut found = vec![];
        scrolls(&n, &laid, &mut found);
        let (page, l) = found.into_iter().max_by(|a, b| a.1.rect.x.total_cmp(&b.1.rect.x)).unwrap();
        walk(page, l, &mut |n, _| text(n, &mut inside));
        (all, inside, l.rect)
    };
    run(&mut app, Do::Open(Tab::Bar));
    let (all, inside, area) = scrolled(&app, "cai-kho-ghim");
    for fixed in ["Kho tiện ích", "Tất cả", "Viết code"] {
        assert!(all.iter().any(|t| t == fixed), "thiếu {fixed}");
    }
    assert!(!inside.iter().any(|t| t == "Kho tiện ích" || t == "Tất cả"));
    assert!(area.h > 300.0, "danh sách còn quá ít chỗ: {area:?}");
    assert!(!all.iter().any(|t| t == "Vị trí thanh"));

    run(&mut app, Do::Query("mạng".into()));
    let (all, inside, _) = scrolled(&app, "cai-kho-ghim-tim");
    assert!(all.iter().any(|t| t == "Kho tiện ích") && !inside.iter().any(|t| t == "Kho tiện ích"));

    run(&mut app, Do::Open(Tab::Look));
    let (_, inside, _) = scrolled(&app, "cai-giao-dien");
    for moved in ["Vị trí thanh", "Hiện trên màn hình phụ", "Khi app toàn màn hình"] {
        assert!(inside.iter().any(|t| t == moved), "thiếu {moved}");
    }
}

/// Thanh thời gian của bài hát: bấm hay kéo chỗ nào thì nhạc tới chỗ đó, núm hiện khi chuột ở trên mà không xê dịch gì.
#[test]
fn the_song_bar_can_be_dragged_and_shows_a_knob_only_when_needed() {
    let ink = Ink::new().unwrap();
    let mut app = app(&ink);
    let bar = |app: &App, name: &str| {
        let n = view::panel(&Cx::new(app, 0, &ink), Page::Home);
        let laid = draw(name, &ink, &n);
        let tree = hit::build(&n, &laid, (0.0, 0.0), &HashMap::new());
        let t = tree.targets.iter().find(|t| t.drag.is_some()).map(|t| (t.rect, t.drag.clone().unwrap()));
        let reached = t.as_ref().map(|(r, _)| {
            // Thanh mảnh nhưng vùng bấm vẫn đủ cao.
            hit::at(&tree, r.x + r.w * 0.5, r.y + r.h * 0.5 + 12.0).is_some_and(|t| t.drag.is_some())
        });
        (t, reached, laid.rect)
    };
    let (still, reached, size) = bar(&app, "tua-dung-yen");
    let (rect, drag) = still.expect("bài đang phát phải kéo được");
    assert_eq!(reached, Some(true));
    assert_eq!(drag.at(0.0, rect.w), Action::Seek(0));
    assert_eq!(drag.at(rect.w, rect.w), Action::Seek(1_000));
    assert_eq!(drag.at(rect.w * 0.5, rect.w), Action::Seek(500));

    app.on(10, Msg::Do(0, Action::SeekNear(true)));
    let (near, _, size_near) = bar(&app, "tua-tro-vao");
    assert_eq!((near.unwrap().0, size_near), (rect, size), "hiện núm thì không được xê dịch gì");
    app.on(20, Msg::Do(0, Action::Seek(800)));
    bar(&app, "tua-dang-keo");

    app.media.as_mut().unwrap().can_seek = false;
    assert!(bar(&app, "tua-khong-cho").0.is_none(), "app nhạc không cho tua thì không mời kéo");
}
