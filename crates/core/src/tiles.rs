//! Các ô trong bảng chính của pill: có ô nào, xếp theo thứ tự nào.

use crate::app::{App, Open};
use crate::config::{Edit, Value, MAX_PAGES, PillPage, PillConfig};
use crate::msg::{Effect, Menu, Place, Sorted};
use crate::settings::code;
use crate::widget::{self, WidgetId};

/// Mã ô luôn có bit 1, nên các mốc thả trên thanh chọn trang không thể trùng ô.
pub fn page_slot(page: usize) -> u64 {
    4 * (page as u64 + 1)
}

impl PillConfig {
    fn list(&mut self, page: usize) -> &mut Vec<String> {
        if page == 0 { &mut self.o } else { &mut self.trang[page - 1].o }
    }

    fn remove_tile(&mut self, id: &str) {
        self.o.retain(|x| x != id);
        for p in &mut self.trang {
            p.o.retain(|x| x != id);
        }
    }
}

/// Ô đang được kéo đổi chỗ.
pub struct TileSorting {
    pub id: WidgetId,
    /// Đã ra khỏi bảng: thả tay là bỏ ô.
    pub away: bool,
    /// Kéo từ kho mục chưa có trong pill.
    from_spare: bool,
    before: PillConfig,
    page: usize,
}

impl App {
    pub fn page_index(&self) -> usize {
        self.pill_page.min(self.config.pill.trang.len())
    }

    pub fn extra_page(&self) -> Option<&PillPage> {
        self.config.pill.trang.get(self.page_index().checked_sub(1)?)
    }

    pub fn page_name(&self) -> &str {
        self.extra_page().map_or(&self.config.pill.ten, |p| &p.ten)
    }

    pub fn tile_page(&self, id: &str) -> Option<usize> {
        let pill = &self.config.pill;
        if id == "lich" && !pill.hom_nay {
            return None;
        }
        if pill.o.iter().any(|x| x == id) {
            return Some(0);
        }
        pill.trang.iter().position(|p| p.id.is_empty() && p.o.iter().any(|x| x == id)).map(|i| i + 1)
    }

    /// Chỉ đọc nguồn cho trang hiện tại. Không giữ chuỗi lạ trong kho tên plugin.
    pub fn tiles(&self) -> Vec<WidgetId> {
        let ids = match self.extra_page() {
            Some(p) if !p.id.is_empty() => return vec![],
            Some(p) => &p.o,
            None => &self.config.pill.o,
        };
        let mut out = Vec::with_capacity(ids.len());
        for name in ids {
            let known = widget::find_tile(name).map(|i| i.id)
                .or_else(|| self.widgets.plugins.iter().find(|p| p.id == name).map(|p| p.id));
            if let Some(id) = known && !out.contains(&id) && self.tile_page(id) == Some(self.page_index()) {
                out.push(id);
            }
        }
        out
    }

    pub(crate) fn select_page(&mut self, page: usize) {
        self.pill_page = page.min(self.config.pill.trang.len());
        if let Some(s) = self.settings.as_mut().filter(|s| s.tab == crate::settings::Tab::Pill) {
            s.delete_page = false;
            s.editing = None;
            s.picked = None;
            s.pill_reveal = None;
        }
    }

    pub(crate) fn add_page(&mut self, lyrics: bool, fx: &mut Vec<Effect>) {
        let pages = &mut self.config.pill.trang;
        if pages.len() + 1 >= MAX_PAGES || (lyrics && pages.iter().any(|p| p.id == "loi")) {
            return;
        }
        if lyrics { self.config.pill.bo_trang_loi = false; }
        pages.push(PillPage { id: if lyrics { "loi".into() } else { String::new() }, ..Default::default() });
        self.select_page(self.config.pill.trang.len());
        self.save_pages(None, fx);
    }

    pub(crate) fn rename_page(&mut self, text: &str, fx: &mut Vec<Effect>) {
        let name: String = text.trim().chars().take(48).collect();
        let page = self.page_index();
        if page == 0 {
            self.config.pill.ten.clone_from(&name);
            fx.push(Effect::EditConfig(Edit::Put("pill".into(), "ten".into(), Value::Text(name))));
        } else {
            self.config.pill.trang[page - 1].ten = name;
            self.save_pages(None, fx);
        }
    }

    pub(crate) fn delete_page(&mut self, confirm: bool, fx: &mut Vec<Effect>) {
        if confirm && !self.settings.as_ref().is_some_and(|s| s.delete_page) {
            return;
        }
        let page = self.page_index();
        let Some(p) = self.extra_page() else { return };
        if !p.o.is_empty() && !confirm {
            if let Some(s) = &mut self.settings {
                s.delete_page = true;
            }
            return;
        }
        if self.config.pill.trang.remove(page - 1).id == "loi" {
            self.config.pill.bo_trang_loi = true;
        }
        self.select_page(page);
        self.save_pages(Some(page - 1), fx);
    }

    /// Mọi thứ thêm được vào bảng chính mà chưa có trong đó. Hình nền và hàng app chỉ hợp với thanh.
    pub fn spare_tiles(&self) -> Vec<WidgetId> {
        let own = widget::PILL_ONLY.iter().chain(widget::ALL.iter()).map(|i| i.id);
        own.chain(self.widgets.plugins.iter().map(|p| p.id))
            .filter(|id| !matches!(*id, "hinh_nen" | "ung_dung") && self.tile_page(id).is_none())
            .collect()
    }

    pub(crate) fn put_tile(&mut self, id: WidgetId, on: bool, fx: &mut Vec<Effect>) {
        if matches!(self.open, Some(Open { place: Place::Menu(Menu::Cluster(_)), .. })) {
            self.set_open(None, fx);
        }
        let page = if self.extra_page().is_some_and(|p| !p.id.is_empty()) { 0 } else { self.page_index() };
        let pill = &mut self.config.pill;
        pill.remove_tile(id);
        if on {
            pill.list(page).push(id.into());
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
        if self.config.pill.trang.iter().any(|p| p.id.is_empty()) {
            return self.save_pages(None, fx);
        }
        let list = Value::List(self.config.pill.o.clone());
        fx.push(Effect::EditConfig(Edit::Put("pill".into(), "o".into(), list)));
    }

    fn save_pages(&self, removed: Option<usize>, fx: &mut Vec<Effect>) {
        let pill = &self.config.pill;
        fx.push(Effect::EditConfig(Edit::PillPages { first: pill.o.clone(), pages: pill.trang.clone(), removed }));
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
                    before: self.config.pill.clone(),
                    page: self.page_index(),
                });
                self.keep_panel(true);
            }
            return;
        }
        let page = self.page_index();
        let Some(sorting) = &mut self.tile_sorting else { return };
        let id = sorting.id;
        match step {
            Sorted::Start | Sorted::Over(_) => {}
            Sorted::Near(slot, after) => {
                sorting.away = false;
                if id == "lich" && !self.config.pill.hom_nay {
                    self.config.pill.hom_nay = true;
                }
                let dest = (0..=self.config.pill.trang.len()).find(|&i| page_slot(i) == slot).unwrap_or(page);
                if dest > 0 && !self.config.pill.trang[dest - 1].id.is_empty() {
                    return;
                }
                self.config.pill.remove_tile(id);
                let o = self.config.pill.list(dest);
                let at = o.iter().position(|x| code(x) == slot).map_or(o.len(), |i| i + usize::from(after));
                o.insert(at, id.into());
                if page != dest { self.select_page(dest); }
            }
            Sorted::Away => {
                sorting.away = true;
                if sorting.from_spare {
                    self.config.pill.o.clone_from(&sorting.before.o);
                    self.config.pill.trang.clone_from(&sorting.before.trang);
                    self.config.pill.hom_nay = sorting.before.hom_nay;
                } else {
                    self.config.pill.remove_tile(id);
                }
            }
            Sorted::Cancel => {
                self.config.pill.o = std::mem::take(&mut sorting.before.o);
                self.config.pill.trang = std::mem::take(&mut sorting.before.trang);
                self.config.pill.hom_nay = sorting.before.hom_nay;
                self.pill_page = sorting.page;
            }
            Sorted::Drop => {
                let hom_nay_changed = self.config.pill.hom_nay != sorting.before.hom_nay;
                let moved = sorting.before.o != self.config.pill.o || sorting.before.trang != self.config.pill.trang;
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
        app.config.pill.trang.clear();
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
    fn pages_round_trip_without_losing_comments_or_loading_missing_plugins() {
        let src = "[pill]\no = ['viec'] # đầu\n[[pill.trang]]\nten = 'Máy' # tên\no = ['viec','mang','plugin-da-go']\n";
        let mut app = App::new(config::parse(src).unwrap(), Saved::default());
        assert_eq!(app.tiles(), ["viec"]);
        run(&mut app, Do::PillPage(2));
        assert_eq!(app.tiles(), ["mang"]);
        assert!(!app.spare_tiles().contains(&"viec"));
        let mut fx = vec![];
        app.rename_page("Mạng", &mut fx);
        let Effect::EditConfig(edit) = &fx[0] else { panic!() };
        let out = config::edit(src, edit).unwrap();
        assert!(out.contains("# tên") && out.contains("# đầu"));
        assert_eq!(config::parse(&out).unwrap().pill, app.config.pill);
        for _ in 0..8 {
            run(&mut app, Do::AddPage(true));
            run(&mut app, Do::AddPage(false));
        }
        assert_eq!(app.config.pill.trang.len(), 5);
        assert_eq!(app.config.pill.trang.iter().filter(|p| p.id == "loi").count(), 1);
    }

    #[test]
    fn default_lyrics_migrate_once_respect_capacity_and_stay_deleted() {
        for src in ["", "[pill]\n", config::DEFAULT] {
            assert_eq!(config::parse(src).unwrap().pill.trang, Config::default().pill.trang);
        }
        let custom = "[[pill.trang]]\nten = 'Máy' # ghi chú\no = ['mang']\n";
        let full = custom.repeat(MAX_PAGES - 1);
        let pages = config::parse(&full).unwrap().pill.trang;
        assert_eq!(pages.len(), MAX_PAGES - 1);
        assert!(pages.iter().all(|p| p.ten == "Máy"));
        let mut src = custom.to_string();
        let mut app = App::new(config::parse(&src).unwrap(), Saved::default());
        assert_eq!(app.config.pill.trang[0].id, "loi");
        assert_eq!(app.config.pill.trang[1].ten, "Máy");
        for action in [Do::PillPage(1), Do::DeletePage(false), Do::AddPage(true), Do::AddPage(true)] {
            for effect in run(&mut app, action) {
                if let Effect::EditConfig(e) = effect { src = config::edit(&src, &e).unwrap(); }
            }
            let cfg = config::parse(&src).unwrap();
            assert_eq!(cfg.pill, app.config.pill);
            assert!(src.contains("# ghi chú"));
            app = App::new(cfg, Saved::default());
            app.select_page(1);
        }
        assert_eq!(app.config.pill.trang.len(), 2);
        assert_eq!(app.config.pill.trang[1].id, "loi");
    }

    #[test]
    fn adding_and_deleting_pages_keeps_adjacent_notes() {
        let mut src = "[pill]\no = [\n # còn ở trang đầu\n 'viec',\n]\n[t3code]\nenabled = false\n".to_owned();
        let mut app = App::new(config::parse(&src).unwrap(), Saved::default());
        for action in [Do::AddPage(false), Do::AddPage(true), Do::PillPage(1), Do::DeletePage(false), Do::DeletePage(false)] {
            for effect in run(&mut app, action) {
                if let Effect::EditConfig(edit) = effect {
                    src = config::edit(&src, &edit).unwrap();
                }
            }
            assert_eq!(config::parse(&src).unwrap().pill, app.config.pill);
            assert!(src.contains("# còn ở trang đầu") && src.contains("[t3code]"));
        }
        assert!(!src.contains("[[pill.trang]]"));
    }

    #[test]
    fn page_confirmation_cannot_delete_the_replacement_page_after_reload() {
        use crate::msg::Event;
        let mut app = app();
        run(&mut app, Do::Tiles(None));
        run(&mut app, Do::AddPage(false));
        run(&mut app, Do::Tile("mang", true));
        run(&mut app, Do::DeletePage(false));
        assert!(app.settings.as_ref().unwrap().delete_page);
        let mut fresh = app.config.clone();
        fresh.pill.trang[0].o = vec!["nhac".into()];
        app.on(50, Msg::Event(Event::Config(Box::new(fresh.clone()))));
        assert!(!app.settings.as_ref().unwrap().delete_page);
        run(&mut app, Do::DeletePage(true));
        assert_eq!(app.config.pill, fresh.pill);
    }

    #[test]
    fn reloading_pages_during_sort_cannot_restore_a_deleted_page() {
        use crate::msg::Event;
        for end in [Sorted::Cancel, Sorted::Drop] {
            let mut app = app();
            run(&mut app, Do::Tiles(None));
            run(&mut app, Do::AddPage(false));
            run(&mut app, Do::PillPage(0));
            step(&mut app, "viec", Sorted::Start);
            step(&mut app, "viec", Sorted::Near(page_slot(1), false));
            let mut fresh = Config::default();
            fresh.pill.trang.clear();
            app.on(50, Msg::Event(Event::Config(Box::new(fresh.clone()))));
            step(&mut app, "viec", Sorted::Away);
            let fx = step(&mut app, "viec", end);
            assert_eq!(app.config.pill, fresh.pill);
            assert!(!fx.iter().any(|e| matches!(e, Effect::EditConfig(_))));
            assert!(app.tile_sorting.is_none());
        }
    }

    #[test]
    fn move_between_pages_cancel_confirm_delete_and_return_to_stock() {
        let mut app = app();
        run(&mut app, Do::Tiles(None));
        run(&mut app, Do::AddPage(false));
        for end in [Sorted::Cancel, Sorted::Drop] {
            run(&mut app, Do::PillPage(0));
            step(&mut app, "viec", Sorted::Start);
            step(&mut app, "viec", Sorted::Near(page_slot(1), false));
            assert_eq!(app.tiles(), ["viec"]);
            assert!(!app.config.pill.o.iter().any(|x| x == "viec"));
            step(&mut app, "viec", end);
            assert_eq!(app.tile_page("viec"), Some(usize::from(end == Sorted::Drop)));
        }
        run(&mut app, Do::DeletePage(false));
        assert!(app.settings.as_ref().unwrap().delete_page);
        assert_eq!(app.page_index(), 1);
        run(&mut app, Do::DeletePage(true));
        assert_eq!(app.page_index(), 0);
        assert!(app.spare_tiles().contains(&"viec"));
    }

    #[test]
    fn code_sources_follow_the_visible_page() {
        let mut app = app();
        app.config.pill.o = vec!["du_an".into()];
        app.config.pill.trang.push(PillPage { o: vec!["cong_dev".into()], ..Default::default() });
        app.on(1, Msg::Do(0, Action::Open(Place::Panel(Page::Home))));
        let look = app.coding.private.look;
        assert!(look.project && !look.ports && !look.containers);
        run(&mut app, Do::PillPage(1));
        let look = app.coding.private.look;
        assert!(!look.project && look.ports && look.containers);
    }

    #[test]
    fn page_only_widget_sleeps_offscreen_and_selection_survives_dismiss() {
        let mut app = app();
        app.config.pill.trang.push(PillPage { o: vec!["mang".into()], ..Default::default() });
        let open = Msg::Do(0, Action::Open(Place::Panel(Page::Home)));
        app.on(1, open.clone());
        assert!(!app.tile_visible("mang"));
        run(&mut app, Do::PillPage(1));
        assert!(app.tile_visible("mang"));
        app.on(30, Msg::Do(0, Action::Dismiss));
        assert!(!app.tile_visible("mang"));
        app.on(40, open);
        assert!(app.tile_visible("mang"));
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
            backdrop: None,
            playing: true,
            can_prev: true,
            can_next: true,
            can_seek: true,
            video: false,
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
