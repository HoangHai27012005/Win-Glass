//! Các ô trong bảng chính của pill: có ô nào, xếp theo thứ tự nào.

use crate::app::{App, Open};
use crate::config::{Edit, Value};
use crate::msg::{Effect, Menu, Place, Sorted};
use crate::settings::code;
use crate::widget::{self, WidgetId, intern};

/// Ô đang được kéo đổi chỗ.
pub struct TileSorting {
    pub id: WidgetId,
    /// Đã ra khỏi bảng: thả tay là bỏ ô.
    pub away: bool,
    /// Kéo từ kho mục chưa có trong pill.
    from_spare: bool,
    before: Vec<String>,
    before_hom_nay: bool,
}

impl App {
    /// Các ô của bảng chính theo thứ tự người dùng xếp, kể cả ô đang chưa có gì để hiện.
    pub fn tiles(&self) -> Vec<WidgetId> {
        let pill = &self.config.pill;
        let mut out: Vec<WidgetId> = Vec::with_capacity(pill.o.len());
        for id in pill.o.iter().map(|id| intern(id)) {
            if !out.contains(&id) && (id != "lich" || pill.hom_nay) {
                out.push(id);
            }
        }
        out
    }

    /// Mọi thứ thêm được vào bảng chính mà chưa có trong đó. Hình nền và hàng app chỉ hợp với thanh.
    pub fn spare_tiles(&self) -> Vec<WidgetId> {
        let used = self.tiles();
        let own = widget::PILL_ONLY.iter().chain(widget::ALL.iter()).map(|i| i.id);
        own.chain(self.widgets.plugins.iter().map(|p| p.id))
            .filter(|id| !matches!(*id, "hinh_nen" | "ung_dung") && !used.contains(id))
            .collect()
    }

    pub(crate) fn put_tile(&mut self, id: WidgetId, on: bool, fx: &mut Vec<Effect>) {
        if matches!(self.open, Some(Open { place: Place::Menu(Menu::Cluster(_)), .. })) {
            self.set_open(None, fx);
        }
        let pill = &mut self.config.pill;
        pill.o.retain(|x| x != id);
        if on {
            pill.o.push(id.into());
            // Người dùng từng tắt thẻ Hôm nay bằng khoá riêng của nó.
            if id == "lich" && !pill.hom_nay {
                pill.hom_nay = true;
                fx.push(Effect::EditConfig(Edit::Put("pill".into(), "hom_nay".into(), Value::Bool(true))));
            }
            if let Some(s) = self.settings.as_mut().filter(|s| s.tab == crate::settings::Tab::Pill) {
                s.picked = Some(id);
                let turn = s.pill_reveal.map_or(1, |(_, t)| t.wrapping_add(1));
                s.pill_reveal = Some((id, turn));
            }
        } else if let Some(s) = self.settings.as_mut().filter(|s| s.picked == Some(id)) {
            s.picked = None;
        }
        self.save_tiles(fx);
    }

    fn save_tiles(&self, fx: &mut Vec<Effect>) {
        let list = Value::List(self.config.pill.o.clone());
        fx.push(Effect::EditConfig(Edit::Put("pill".into(), "o".into(), list)));
    }

    pub(crate) fn sort_tile(&mut self, carried: u64, step: Sorted, fx: &mut Vec<Effect>) {
        if step == Sorted::Start {
            let found = self
                .tiles()
                .into_iter()
                .find(|id| code(id) == carried)
                .map(|id| (id, false))
                .or_else(|| self.spare_tiles().into_iter().find(|id| code(id) == carried).map(|id| (id, true)));
            if let Some((id, from_spare)) = found {
                self.tile_sorting = Some(TileSorting {
                    id,
                    away: from_spare,
                    from_spare,
                    before: self.config.pill.o.clone(),
                    before_hom_nay: self.config.pill.hom_nay,
                });
                self.keep_panel(true);
            }
            return;
        }
        let Some(sorting) = &mut self.tile_sorting else { return };
        let id = sorting.id;
        match step {
            Sorted::Start | Sorted::Over(_) => {}
            Sorted::Near(slot, after) => {
                sorting.away = false;
                if id == "lich" && !self.config.pill.hom_nay {
                    self.config.pill.hom_nay = true;
                }
                let o = &mut self.config.pill.o;
                o.retain(|x| x != id);
                let at = o.iter().position(|x| code(x) == slot).map_or(o.len(), |i| i + usize::from(after));
                o.insert(at, id.into());
            }
            Sorted::Away => {
                sorting.away = true;
                if sorting.from_spare {
                    self.config.pill.o.clone_from(&sorting.before);
                    self.config.pill.hom_nay = sorting.before_hom_nay;
                } else {
                    self.config.pill.o.retain(|x| x != id);
                }
            }
            Sorted::Cancel => {
                self.config.pill.o = std::mem::take(&mut sorting.before);
                self.config.pill.hom_nay = sorting.before_hom_nay;
            }
            Sorted::Drop => {
                let hom_nay_changed = self.config.pill.hom_nay != sorting.before_hom_nay;
                let moved = sorting.before != self.config.pill.o;
                let away = sorting.away;
                if hom_nay_changed {
                    fx.push(Effect::EditConfig(Edit::Put(
                        "pill".into(),
                        "hom_nay".into(),
                        Value::Bool(self.config.pill.hom_nay),
                    )));
                }
                if moved {
                    self.save_tiles(fx);
                }
                if away
                    && let Some(s) = self.settings.as_mut().filter(|s| s.picked == Some(id))
                {
                    s.picked = None;
                }
            }
        }
        if matches!(step, Sorted::Drop | Sorted::Cancel) {
            self.tile_sorting = None;
            self.keep_panel(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{self, Config};
    use crate::data::Saved;
    use crate::msg::{Action, Msg, Page};
    use crate::settings::{Do, Tab};

    fn app() -> App {
        let mut app = App::new(Config::default(), Saved::default());
        app.config.pill.o = ["agent", "viec", "ke", "lich"].map(String::from).into();
        app
    }

    fn run(app: &mut App, what: Do) -> Vec<Effect> {
        app.on(app.now + 10, Msg::Do(0, Action::Settings(what)))
    }

    fn step(app: &mut App, id: &str, step: Sorted) -> Vec<Effect> {
        run(app, Do::TileSort { id: code(id), step })
    }

    fn put(key: &str, value: Value) -> Effect {
        Effect::EditConfig(Edit::Put("pill".into(), key.into(), value))
    }

    fn list(ids: &[&str]) -> Value {
        Value::List(ids.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn default_order_reads_the_same_from_the_sample_file_and_from_an_old_one() {
        let usual = Config::default().pill.o;
        assert_eq!(config::parse(config::DEFAULT).unwrap().pill.o, usual);
        assert_eq!(config::parse("[pill]\nmo_bang = \"bam\"\n").unwrap().pill.o, usual);
        assert!(usual.iter().all(|id| widget::find_tile(id).is_some()), "{usual:?}");

        // Người đã tắt thẻ Hôm nay bằng khoá cũ thì vẫn tắt.
        let mut app = App::new(config::parse("[pill]\nhom_nay = false\n").unwrap(), Saved::default());
        assert!(!app.tiles().contains(&"lich"));
        assert!(app.spare_tiles().contains(&"lich"));
        let fx = run(&mut app, Do::Tile("lich", true));
        assert!(fx.contains(&put("hom_nay", Value::Bool(true))));
        assert_eq!(app.tiles().last(), Some(&"lich"));
    }

    #[test]
    fn a_tile_moves_while_dragged_and_is_saved_when_dropped() {
        let mut app = app();
        step(&mut app, "ke", Sorted::Start);
        assert_eq!(step(&mut app, "ke", Sorted::Near(code("agent"), false)), [], "chưa thả thì chưa ghi file");
        assert_eq!(app.tiles(), ["ke", "agent", "viec", "lich"]);
        step(&mut app, "ke", Sorted::Near(code("agent"), true));
        assert_eq!(app.tiles(), ["agent", "ke", "viec", "lich"]);
        assert_eq!(step(&mut app, "ke", Sorted::Drop), [put("o", list(&["agent", "ke", "viec", "lich"]))]);
        assert!(app.tile_sorting.is_none());

        step(&mut app, "viec", Sorted::Start);
        step(&mut app, "viec", Sorted::Away);
        assert_eq!(app.tiles(), ["agent", "ke", "lich"]);
        assert_eq!(step(&mut app, "viec", Sorted::Cancel), []);
        assert_eq!(app.tiles(), ["agent", "ke", "viec", "lich"]);

        step(&mut app, "viec", Sorted::Start);
        step(&mut app, "viec", Sorted::Away);
        assert_eq!(step(&mut app, "viec", Sorted::Drop), [put("o", list(&["agent", "ke", "lich"]))]);
        assert!(app.spare_tiles().contains(&"viec"));
    }

    #[test]
    fn dragging_a_tile_out_keeps_the_panel_open_until_the_drop() {
        let mut app = app();
        app.on(0, Msg::Do(0, Action::PillEnter));
        app.on(1_000, Msg::Event(crate::msg::Event::Wake));
        let open = |app: &App| matches!(app.open, Some(Open { place: Place::Panel(Page::Home), .. }));
        assert!(open(&app));
        step(&mut app, "ke", Sorted::Start);
        step(&mut app, "ke", Sorted::Away);
        let now = app.now;
        app.on(now, Msg::Do(0, Action::PillLeave));
        app.on(now + 5_000, Msg::Event(crate::msg::Event::Wake));
        assert!(open(&app), "đang kéo thì bảng không được đóng");
        step(&mut app, "ke", Sorted::Drop);
        let now = app.now;
        app.on(now + 5_000, Msg::Event(crate::msg::Event::Wake));
        assert!(!open(&app), "thả ở ngoài thì bảng đóng như khi rời pill");
    }

    #[test]
    fn widgets_in_the_pill_are_read_only_while_the_home_page_is_open() {
        let mut app = app();
        app.config.pill.o = ["mang", "viec"].map(String::from).into();
        let wanted = |fx: &[Effect]| {
            fx.iter().rev().find_map(|e| match e {
                Effect::Widgets(on, _) => Some(on.contains(&"mang")),
                _ => None,
            })
        };
        let open = |page| Msg::Do(0, Action::Open(Place::Panel(page)));
        assert_eq!(wanted(&app.on(10, open(Page::Home))), Some(true));
        assert_eq!(wanted(&app.on(20, open(Page::Todos))), Some(false));
        app.on(30, open(Page::Home));
        assert_eq!(wanted(&app.on(40, Msg::Do(0, Action::Dismiss))), Some(false));
    }

    #[test]
    fn a_tile_opens_its_own_line_in_settings_and_removing_it_clears_the_pick() {
        let mut app = app();
        run(&mut app, Do::Tiles(Some("ke")));
        let s = app.settings.as_ref().unwrap();
        assert_eq!((s.tab, s.picked), (Tab::Pill, Some("ke")));
        run(&mut app, Do::Tile("ke", false));
        assert_eq!(app.settings.as_ref().unwrap().picked, None);
        assert_eq!(app.tiles(), ["agent", "viec", "lich"]);
    }

    #[test]
    fn dragging_a_spare_tile_into_the_middle_outside_or_cancelling() {
        let mut app = app();
        let edits = |fx: Vec<Effect>| fx.into_iter().filter(|e| matches!(e, Effect::EditConfig(_))).collect::<Vec<_>>();
        assert!(app.spare_tiles().contains(&"mang"));

        // Kéo từ kho vào giữa pill rồi thả: nằm đúng chỗ và ghi file.
        assert_eq!(edits(step(&mut app, "mang", Sorted::Start)), []);
        assert!(app.tile_sorting.as_ref().expect("phải nhận mục đang ở kho").away);
        assert_eq!(app.tiles(), ["agent", "viec", "ke", "lich"]);
        assert_eq!(edits(step(&mut app, "mang", Sorted::Near(code("viec"), false))), []);
        assert!(!app.tile_sorting.as_ref().unwrap().away);
        assert_eq!(app.tiles(), ["agent", "mang", "viec", "ke", "lich"]);
        assert_eq!(
            edits(step(&mut app, "mang", Sorted::Drop)),
            [put("o", list(&["agent", "mang", "viec", "ke", "lich"]))]
        );
        assert!(app.tile_sorting.is_none());

        // Kéo từ kho vào pill rồi ra ngoài và thả: không đổi gì, không ghi file.
        step(&mut app, "o_dia", Sorted::Start);
        step(&mut app, "o_dia", Sorted::Near(code("ke"), true));
        assert_eq!(app.tiles(), ["agent", "mang", "viec", "ke", "o_dia", "lich"]);
        step(&mut app, "o_dia", Sorted::Away);
        assert_eq!(app.tiles(), ["agent", "mang", "viec", "ke", "lich"]);
        assert_eq!(edits(step(&mut app, "o_dia", Sorted::Drop)), []);
        assert!(app.spare_tiles().contains(&"o_dia"));

        // Kéo từ kho rồi thả ngay ngoài pill: không đổi gì.
        step(&mut app, "o_dia", Sorted::Start);
        assert_eq!(edits(step(&mut app, "o_dia", Sorted::Drop)), []);
        assert_eq!(app.tiles(), ["agent", "mang", "viec", "ke", "lich"]);

        // Kéo từ kho vào pill rồi bấm Esc: trả lại như trước, không ghi file.
        step(&mut app, "o_dia", Sorted::Start);
        step(&mut app, "o_dia", Sorted::Near(code("agent"), false));
        assert_eq!(app.tiles()[0], "o_dia");
        assert_eq!(edits(step(&mut app, "o_dia", Sorted::Cancel)), []);
        assert_eq!(app.tiles(), ["agent", "mang", "viec", "ke", "lich"]);
        assert!(app.tile_sorting.is_none());
    }

    #[test]
    fn dragging_calendar_from_spare_re_enables_hom_nay_only_when_dropped_inside() {
        let mut app = App::new(config::parse("[pill]\nhom_nay = false\n").unwrap(), Saved::default());
        app.config.pill.o = ["agent", "viec", "lich"].map(String::from).into();
        let edits = |fx: Vec<Effect>| fx.into_iter().filter(|e| matches!(e, Effect::EditConfig(_))).collect::<Vec<_>>();
        assert!(!app.tiles().contains(&"lich"));
        assert!(app.spare_tiles().contains(&"lich"));

        // Kéo vào rồi Esc -> vẫn tắt hom_nay, không đổi gì.
        step(&mut app, "lich", Sorted::Start);
        step(&mut app, "lich", Sorted::Near(code("agent"), false));
        assert!(app.tiles().contains(&"lich"), "đang kéo trong pill phải thấy ô Lịch");
        assert_eq!(edits(step(&mut app, "lich", Sorted::Cancel)), []);
        assert!(!app.config.pill.hom_nay);
        assert!(!app.tiles().contains(&"lich"));

        // Kéo vào rồi kéo ra ngoài thả -> không đổi gì, không ghi gì.
        step(&mut app, "lich", Sorted::Start);
        step(&mut app, "lich", Sorted::Near(code("agent"), false));
        step(&mut app, "lich", Sorted::Away);
        assert!(!app.tiles().contains(&"lich"));
        assert_eq!(edits(step(&mut app, "lich", Sorted::Drop)), []);
        assert!(!app.config.pill.hom_nay);

        // Kéo vào giữa rồi thả -> bật lại hom_nay và ghi đúng vị trí mới.
        step(&mut app, "lich", Sorted::Start);
        step(&mut app, "lich", Sorted::Near(code("agent"), true));
        let fx = edits(step(&mut app, "lich", Sorted::Drop));
        assert!(app.config.pill.hom_nay);
        assert_eq!(app.tiles(), ["agent", "lich", "viec"]);
        assert!(fx.contains(&put("hom_nay", Value::Bool(true))), "{fx:?}");
        assert!(fx.contains(&put("o", list(&["agent", "lich", "viec"]))), "{fx:?}");
    }

    #[test]
    fn clicking_a_spare_tile_on_pill_tab_appends_picks_and_requests_reveal() {
        let mut app = app();
        run(&mut app, Do::Open(Tab::Pill));
        let fx = run(&mut app, Do::Tile("mang", true));
        assert!(fx.contains(&put("o", list(&["agent", "viec", "ke", "lich", "mang"]))));
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.picked, Some("mang"));
        assert_eq!(s.pill_reveal.map(|(id, _)| id), Some("mang"));
        let t1 = s.pill_reveal.unwrap().1;
        run(&mut app, Do::Tile("o_dia", true));
        let s = app.settings.as_ref().unwrap();
        assert_eq!(s.picked, Some("o_dia"));
        assert_eq!(s.pill_reveal, Some(("o_dia", t1 + 1)));
    }

    #[test]
    fn pill_preview_in_settings_polls_pill_widgets_and_ticks_media_until_left() {
        use crate::data::Media;
        let mut app = app();
        app.config.pill.o = ["nhac", "mang", "viec"].map(String::from).into();
        app.media = Some(Media {
            title: "Bài mẫu".into(),
            artist: "Ca sĩ".into(),
            album: String::new(),
            cover: None,
            playing: true,
            can_prev: true,
            can_next: true,
            can_seek: true,
            position: 5_200,
            length: 120_000,
            at: 0,
        });
        let wanted = |fx: &[Effect]| {
            fx.iter().rev().find_map(|e| match e {
                Effect::Widgets(on, _) => Some(on.contains(&"mang")),
                _ => None,
            })
        };
        let wakes = |fx: &[Effect]| {
            fx.iter().rev().find_map(|e| match e {
                Effect::Wake(t) => Some(*t),
                _ => None,
            })
        };
        // Mở Cài đặt -> Pill ("Sắp xếp ô"): bật nguồn tiện ích trong pill và đặt hẹn giờ giây kế cho nhạc.
        let fx = app.on(100, Msg::Do(0, Action::Settings(Do::Open(Tab::Pill))));
        assert_eq!(wanted(&fx), Some(true));
        assert_eq!(wakes(&fx), Some(Some(800)), "phải đánh thức đúng mốc giây kế của bài hát");

        // Chuyển sang "Cách hoạt động": dừng đọc nguồn chỉ dùng cho pill giả lập.
        let fx = app.on(200, Msg::Do(0, Action::Settings(Do::PillMode(true))));
        assert_eq!(wanted(&fx), Some(false));
    }
}
