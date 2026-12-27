use pilune::view::{Cx, settings::search_index_hits};
use pilune_core::settings::Tab;
use pilune_ui::{Ink, sample_pic};

#[test]
fn common_queries_land_on_the_right_control() {
    let ink = Ink::new().unwrap();
    let app = pilune_core::sample::app(&|name| sample_pic(&ink, name));
    let cx = Cx::new(&app, 0, &ink);
    for (query, tab, name) in [
        ("lich google", Tab::Clock, "Nối thêm lịch"),
        ("chan app", Tab::Alerts, "Chặn ứng dụng"),
        ("dat lai tu dau", Tab::Privacy, "Đặt lại từ đầu"),
        ("to chu", Tab::Look, "Cỡ giao diện"),
        ("ẩn thanh", Tab::Look, "Tự ẩn thanh"),
        ("tat nhac", Tab::Music, "Lời bài hát"),
        ("thong bao", Tab::Alerts, "Chỉ hiện thông báo trên pill"),
    ] {
        assert_eq!(
            search_index_hits(&cx, query).first(),
            Some(&(tab, name.to_owned())),
            "{query}"
        );
    }
}

// Các cặp mục/khoá ghi trực tiếp trong giao diện trước khi chia trang.
// So cả các nhánh cần tài khoản, ứng dụng ẩn, hoặc thiết bị phụ mới hiện.
#[test]
fn original_literal_config_keys_remain_in_the_settings_view() {
    let before = "
        cap_nhat tu_dong
        chup dung phim phim_prtsc thu_muc tu_dat_ten
        cong_dev them
        dock giua_dong hien_ten phong_to tach_cua_so xem_truoc
        don_may bo_qua ngay_du_an
        don_ram loai_tru windows_nam_im
        dong_ho giay hai_dong mau muoi_hai ngay thu
        giao_dien chu chuyen_dong co ngon_ngu toc_do
        gio_the_gioi noi
        github bat
        hinh_nen thu_muc
        kho_tam bat
        lich am_lich chuong dau_tuan nhac_sat nhac_som
        mau nhan theo_ung_dung
        nhac bia_dong do_net loi nen_nhac
        nut_nhanh lenh
        phim am_luong ctrl_shift_esc tat_win_khi_choi_game win_a win_b win_n win_s win_v win_x
        pill an_banner an_sau bo_qua_app chua_cho dang giay_tin giu_nhac mep mo_bang tai_file
        quyen quan_tri
        start alt_man_chuot alt_tab alt_tre chi_ghim cong_cu du_an phim_win terminal web
        t3code enabled
        tac_vu lich_su
        tai_xuong qua_hyperdownload thu_muc
        terminal bat cao chu co_chu phim quan_tri vo
        thanh an_man app_theo_man goc_desktop lan_chuot man_phu tin_tren toan_man_hinh tre_hien truot tu_an vi_tri
        thoi_gian_code app bat
        thoi_gian_may bat
        thoi_tiet noi
        tin nguon
        tro_chuyen api bat nguon
    ";
    let source: String = include_str!("../src/view/settings.rs")
        .replace(".into()", "")
        .split_whitespace()
        .collect();
    for line in before.trim().lines() {
        let mut words = line.split_whitespace();
        let section = words.next().unwrap();
        for key in words {
            assert!(
                source.contains(&format!(r#""{section}","{key}""#)),
                "{section}.{key}"
            );
        }
    }
}

#[test]
fn page_reset_and_undo_are_reachable_from_rendered_buttons() {
    use pilune::view::settings::settings;
    use pilune_core::{
        config::{Edit, edit, parse},
        msg::{Action, Effect, Msg},
        settings::Do,
    };
    use pilune_ui::node::{Kind, Node};

    fn has(n: &Node<Action>, action: &Do) -> bool {
        n.on.iter()
            .any(|(_, a)| matches!(a, Action::Settings(d) if d == action))
            || match &n.kind {
                Kind::Row(v) | Kind::Col(v) | Kind::Stack(v) => {
                    v.iter().any(|node| has(node, action))
                }
                _ => false,
            }
    }
    let ink = Ink::new().unwrap();
    let mut app = pilune_core::sample::app(&|name| sample_pic(&ink, name));
    let mut src = "[nhac]\nloi=false\n[pill]\ngiay_tin=9\n".to_owned();
    app.config = parse(&src).unwrap();
    app.on(10, Msg::Do(0, Action::Settings(Do::Open(Tab::Music))));
    for (step, action) in [(11, Do::ResetPage), (12, Do::UndoPage)] {
        let n = settings(&Cx::new(&app, 0, &ink), app.settings.as_ref().unwrap());
        assert!(has(&n, &action));
        let effects = app.on(step, Msg::Do(0, Action::Settings(action)));
        let op = effects
            .iter()
            .find_map(|e| match e {
                Effect::EditConfig(op @ Edit::Page(..)) => Some(op),
                _ => None,
            })
            .unwrap();
        src = edit(&src, op).unwrap();
        app.config = parse(&src).unwrap();
        assert_eq!(app.config.nhac.loi, step == 11);
        assert_eq!(app.config.pill.giay_tin, 9);
    }
}
