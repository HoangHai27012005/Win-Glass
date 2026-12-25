//! Ví dụ dựng ảnh một thành phần bằng bộ vẽ nhỏ và lưu PNG để kiểm tra bằng mắt.
//! Chạy: `cargo run -p pilune-ui --features mau --example ve -- pill-music target/ve.png`

use std::path::PathBuf;
use std::process::ExitCode;

use pilune_core::app::Pill;
use pilune_core::color::BLACK;
use pilune_core::sample;
use pilune_ui::node::*;
use pilune_ui::{Diff, Ink, compare_with, layout, paint, sample_pic, save_png};

fn pill_music_node(ink: &Ink) -> Node<()> {
    let app = sample::app(&|name| sample_pic(ink, name));
    let theme = &app.themes[0];
    let Pill::Media(media) = &app.pill else {
        unreachable!("dữ liệu mẫu mặc định là Pill::Media");
    };
    let cover = media.cover.as_ref().expect("dữ liệu mẫu có ảnh bìa");
    let bars: Vec<Node<()>> = (0..4)
        .map(|_| {
            Node::new(Kind::Space)
                .size(2.5, 14.0)
                .bg(theme.accent_light)
                .radius(2.0)
        })
        .collect();
    let eq = row(bars).gap(2.5).h(Len::Px(14.0));

    row([
        pic(cover, 23.0, 23.0).radius(6.5),
        text(&media.title, 14.5, 600).grow(),
        eq,
    ])
    .size(288.0, 34.0)
    .pad(6.0, 0.0, 14.0, 0.0)
    .gap(9.0)
    .fill(Fill::Down(vec![(0.0, theme.top), (210.0, BLACK)]))
    .radius(17.0)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "pill-music".into());
    let out = PathBuf::from(args.next().unwrap_or_else(|| "target/ve.png".into()));

    let ink = match Ink::new() {
        Ok(i) => i,
        Err(e) => {
            eprintln!("khởi tạo Ink lỗi: {e}");
            return ExitCode::FAILURE;
        }
    };

    let node = match name.as_str() {
        "pill-music" => pill_music_node(&ink),
        other => {
            eprintln!("chưa hỗ trợ mẫu '{other}', hãy dùng 'pill-music'");
            return ExitCode::FAILURE;
        }
    };

    let laid = layout(&ink, &node, 440.0, 800.0);
    let bmp = paint(&ink, &node, &laid, 1.0);
    if let Err(e) = save_png(&bmp, &out) {
        eprintln!("ghi PNG lỗi: {e}");
        return ExitCode::FAILURE;
    }
    println!(
        "đã ghi {} ({}x{})",
        out.display(),
        bmp.w,
        bmp.h
    );

    match compare_with(&name, &bmp, Diff { mean: 4.0, edge: 1.0 }) {
        Ok(d) => {
            println!("so khớp '{name}': mean={:.2}/255, edge={:.2} px", d.mean, d.edge);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("lệch mockup: {e}");
            ExitCode::FAILURE
        }
    }
}
