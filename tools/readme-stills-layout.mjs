// Bố cục từng ảnh trong docs/media: tên file → [html, số điểm ảnh trên một px].
export default ({ the, cot, manHinh, moi, tranh, canh }) => {
  const RONG = 1200, CAO = 750; // tỉ lệ chung để các ô trong README thẳng hàng
  // Một góc màn hình, phóng tối đa z lần nhưng luôn thấy trọn bảng đang mở.
  const goc = (ten, z = 1.5, nen) => {
    const bang = [ten].flat().flatMap(canh).filter(f => f.rect[3] > 60);
    z = Math.min(z, RONG / (Math.max(...bang.map(f => f.rect[2])) + 40), CAO / (Math.max(...bang.map(f => f.rect[1] + f.rect[3])) + 18));
    const rong = RONG / z, giua = (Math.min(...bang.map(f => f.rect[0])) + Math.max(...bang.map(f => f.rect[0] + f.rect[2]))) / 2;
    const x = Math.max(0, Math.min(1440 - rong, giua - rong / 2));
    return [`<div style="width:${RONG}px;height:${CAO}px;overflow:hidden;background:#111"><div style="zoom:${z};margin-left:${-x}px;width:1440px">${manHinh(ten, nen)}</div></div>`, 1];
  };
  // Lời bài hát có bản quyền: chỉ để đọc được câu đang hát.
  const mo = (y, h, huong) => `<i style="position:absolute;left:272px;width:657px;top:${y}px;height:${h}px;backdrop-filter:blur(9px);mask-image:linear-gradient(to ${huong},#0000,#000 14px,#000 calc(100% - 30px),${huong === 'top' ? '#0000' : '#000'})"></i>`;
  const moLoi = ([html, ti]) => [`<div style="position:relative;overflow:hidden;width:${RONG}px;height:${CAO}px">${html}${mo(250, 152, 'top')}${mo(468, 282, 'bottom')}</div>`, ti];
  const ghep = (ten, so = 4) => [`<div class="nen">${cot(ten, so, 380, 20)}</div>`, 1];
  const w = (...a) => a.map(t => `w-${t}`);
  const plugin = moi('p-');
  return {
    music: goc('d-home'),
    // Ảnh động: nền và thanh giữ nguyên, chỉ bảng lời đổi theo từng khung.
    lyrics: [moi('m-').map(t => moLoi(goc(['d-lyrics', t]))[0]), .8],
    planning: ghep(w('lich', 'thu', 'goi', 'viec', 'ghi_chu'), 3),
    'widgets-code': ghep(w('du_an', 'github', 'agent', 'cong_dev', 'server', 'thoi_gian_code', 'do_nghe', 'mau_sac', 'han_muc')),
    'widgets-pc': ghep(w('may_tinh', 'mang', 'ping', 'o_dia', 'thung_rac', 'pin', 'pin_thiet_bi', 'may_chay', 'thoi_gian_may', 'nut_nhanh')),
    'widgets-time': ghep(w('lich', 'goi', 'gio_the_gioi', 'hen_gio', 'bam_gio', 'dem_nguoc', 'nghi', 'tien_do', 'thoi_tiet', 'khong_khi', 'mat_troi', 'mat_trang')),
    'widgets-work': ghep(w('viec', 'nhac_loi', 'ghi_chu', 'kho_tam', 'ke', 'chup', 'tai_xuong', 'doi_don_vi', 'hinh_nen', 'bo_cuc', 'tien_te', 'tin_tuc', 'thu', 'tin_nhan')),
    plugins: ghep(plugin, 6),
  };
};
