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
    before: Vec<String>,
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
        let own = widget::PILL_ONLY.iter().chain(widget::ALL).map(|i| i.id);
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
        }
        if let Some(s) = self.settings.as_mut().filter(|s| s.picked == Some(id)) {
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
            if let Some(id) = self.tiles().into_iter().find(|id| code(id) == carried) {
                self.tile_sorting = Some(TileSorting { id, away: false, before: self.config.pill.o.clone() });
                self.keep_panel(true);
            }
            return;
        }
        let Some(sorting) = &mut self.tile_sorting else { return };
        let (id, o) = (sorting.id, &mut self.config.pill.o);
        match step {
            Sorted::Start => {}
            Sorted::Near(slot, after) => {
                sorting.away = false;
                o.retain(|x| x != id);
                let at = o.iter().position(|x| code(x) == slot).map_or(o.len(), |i| i + usize::from(after));
                o.insert(at, id.into());
            }
            Sorted::Away => {
                sorting.away = true;
                o.retain(|x| x != id);
            }
            Sorted::Cancel => *o = std::mem::take(&mut sorting.before),
            Sorted::Drop => {
                let moved = sorting.before != *o;
                if moved {
                    self.save_tiles(fx);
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
}
