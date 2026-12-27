//! Cùng một danh sách khoá dùng cho dấu thay đổi, đặt lại và hoàn tác.
//! Không đụng tới mật khẩu, tài khoản, tệp cá nhân hay quyền quản trị.
use super::{Config, table_mut};
use crate::settings::Tab;
use std::sync::{Arc, LazyLock, OnceLock};
use toml_edit::{DocumentMut, Item};

pub type Field = (&'static str, &'static str);

pub fn changed(tab: Tab, cfg: &Config) -> Vec<Field> {
    static DEFAULTS: LazyLock<Config> = LazyLock::new(Config::default);
    let mut fields = Vec::new();
    macro_rules! check {
        ($($section:ident { $($key:ident),+ })+) => {{
            $($(if cfg.$section.$key != DEFAULTS.$section.$key {
                fields.push((stringify!($section), stringify!($key)));
            })+)+
        }};
    }
    match tab {
        Tab::Bar => check! { thanh { trai, phai, an_cum } may_tinh { hien } han_muc { hien } },
        Tab::Look => check! {
            thanh { vi_tri, man_phu, goc_desktop, cach_mep, bong, an_man, app_theo_man, tin_tren,
                toan_man_hinh, tu_an, tre_hien, truot, lan_chuot, bam_doi, bam_giua, chieu_cao, co_icon, an_trang_thai }
            pill { dang, mep, chua_cho, an_sau, giu_nhac }
            giao_dien { ngon_ngu, co, chu, chuyen_dong, toc_do, kinh, chu_de, chat_lieu, nen_tren,
                nen_duoi, bo_goc, vien_manh, kinh_mo, kinh_phu, kinh_dam }
            mau { theo_ung_dung, nhan }
        },
        Tab::Walls => check! { hinh_nen { thu_muc } },
        Tab::Pill => check! { pill { mo_bang, o, trang, bo_trang_loi } kho_tam { bat } },
        Tab::Music => check! { nhac { loi, bia_dong, nen_nhac, do_net } },
        Tab::Alerts => {
            check! { pill { giay_tin, an_banner, bo_qua_app, tai_file } tai_xuong { thu_muc, qua_hyperdownload } }
        }
        Tab::Apps => check! {
            dock { phong_to, giua_dong, hien_ten, tach_cua_so, xem_truoc }
            khay { an } ung_dung { an, icon } thoi_gian_code { bat, app } thoi_gian_may { bat } cong_dev { them }
        },
        Tab::Start => check! {
            start { terminal, an, chi_ghim, du_an, phim_win, alt_tab, alt_man_chuot, alt_tre, web, cong_cu }
            phim { tat_win_khi_choi_game, win_a, win_b, win_v, win_n, win_s, win_x, ctrl_shift_esc, am_luong }
            terminal { bat, phim, vo, cao, chu, co_chu }
            chup { tu_dat_ten, dung, phim_prtsc, phim, thu_muc }
        },
        Tab::Ai => {
            check! { github { bat } t3code { enabled } tro_chuyen { bat, phim, nguon, api, dia_chi, model }
            nut_nhanh { lenh } theo_doi { server } }
        }
        Tab::Clock => check! {
            lich { nhac_som, nhac_sat, chuong, am_lich, dau_tuan }
            dong_ho { muoi_hai, giay, thu, hai_dong, ngay, mau }
            thoi_tiet { noi, vi_do, kinh_do } gio_the_gioi { noi } tin { nguon }
        },
        Tab::Memory => {
            check! { don_ram { vung, loai_tru, tu_don, windows_nam_im } don_may { ngay_du_an, bo_qua } }
        }
        Tab::Privacy => check! { tac_vu { lich_su } },
        Tab::Hello | Tab::About | Tab::Plugins | Tab::Sort => {}
    }
    fields
}

// Luồng ghi lấy giá trị trong lúc giữ khoá tệp. Chỉ giữ các khoá đã bỏ,
// không sao chép toàn bộ cấu hình hoặc ghi đè thay đổi mới khi hoàn tác.
type Backup = Vec<(Field, Item)>;

#[derive(Clone, Default)]
pub struct PageReset(Arc<OnceLock<Backup>>);

impl PartialEq for PageReset {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for PageReset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PageReset")
    }
}

impl PageReset {
    pub(super) fn apply(&self, doc: &mut DocumentMut, tab: Tab, undo: bool) -> Result<(), String> {
        if undo {
            let Some(backup) = self.0.get() else {
                return Err(crate::t!("Chưa có bản hoàn tác", "Nothing to undo").into());
            };
            for ((section, key), value) in backup {
                let table = table_mut(doc, section)?;
                if !table.contains_key(key) {
                    table.insert(key, value.clone());
                }
            }
        } else {
            let mut backup = Vec::new();
            for (section, key) in changed(tab, &super::parse(&doc.to_string())?) {
                if let Some(value) = table_mut(doc, section)?.remove(key) {
                    backup.push(((section, key), value));
                }
            }
            self.0
                .set(backup)
                .map_err(|_| crate::t!("Đã đặt lại", "Already reset"))?;
        }
        Ok(())
    }
}

#[test]
fn reset_and_undo_preserve_other_pages_and_newer_edits() {
    use super::{Edit, edit, parse};
    let src = "[nhac]\nloi = false # test\nbia_dong = false\n[pill]\ngiay_tin = 12\n";
    let backup = PageReset::default();
    let reset = edit(src, &Edit::Page(Tab::Music, backup.clone(), false)).unwrap();
    assert_eq!(parse(&reset).unwrap().nhac, Config::default().nhac);
    assert_eq!(parse(&reset).unwrap().pill.giay_tin, 12);
    let edited = reset.replace("[nhac]", "[nhac]\nbia_dong = true");
    let restored = edit(&edited, &Edit::Page(Tab::Music, backup, true)).unwrap();
    assert!(restored.contains("# test"));
    assert!(!parse(&restored).unwrap().nhac.loi);
    assert!(parse(&restored).unwrap().nhac.bia_dong);
}
