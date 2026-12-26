"""Soát literal tiếng Việt trong mã Rust. Mặc định quét mọi crates/*/src."""
import argparse
import re
from collections import Counter
from pathlib import Path

VI = re.compile("[àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ]", re.I)
TOKEN = re.compile(
    r'//[^\n]*|/\*.*?\*/|(?:b|c)?r(?P<hash>#+|)"(?s:.*?)"(?P=hash)|'
    r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\\n])\'|'
    r'#\s*\[\s*(?:cfg\s*\(\s*test\s*\)|test)\s*\]|'
    r'\.log\s*\(|\b(?:t|tf|log|trace|debug|info|warn|error|eprintln|println|assert(?:_eq|_ne)?|debug_assert(?:_eq|_ne)?)\s*!\s*[\[({]|'
    r'[{}()\[\];]', re.S
)
ALLOW = {
    ("view/cards.rs", "Tiến trình"): "khoá chuyển động pc-tile",
    ("view/pill.rs", "Cắm sạc "): "nhận diện thông báo pin",
    ("view/pill.rs", "Rút sạc "): "nhận diện thông báo pin",
    ("view/pill.rs", "Còn "): "nhận diện thông báo pin",
    **{("view/panel.rs", name): "so khớp icon dọn máy" for name in (
        "File tạm của bạn", "File tạm Windows", "Ảnh thu nhỏ", "Báo lỗi app", "Thùng rác",
    )},
    ("view/settings.rs", "Bar/tìm"): "khoá trang",
    ("view/settings.rs", "Tiếng Việt"): "tên ngôn ngữ",
    ("view/sort.rs", "{năm}"): "token luật",
    ("view/sort.rs", "{tháng}"): "token luật",
    ("view/pill.rs", "File cấu hình sai"): "nhận diện lỗi cấu hình",
}


def scan(path, skipped):
    src = path.read_text(encoding="utf-8-sig")
    depth = 0
    skip = None
    test = False
    line = 1
    last = 0
    for match in TOKEN.finditer(src):
        token = match[0]
        line += src.count("\n", last, match.start())
        last = match.start()
        if token.startswith(("//", "/*", "'")):
            continue
        if token.startswith("#") and skip is None:
            test = True
        elif token[-1] in "{[(" and '"' not in token:
            if skip is None and (len(token) > 1 or (test and token == "{")):
                skip = depth
                test = False
            depth += 1
        elif token in ("}", "]", ")"):
            depth -= 1
            if depth == skip:
                skip = None
        elif token == ";":
            test = False
        elif skip is None and not test and VI.search(token):
            value = token[token.index('"') + 1:token.rindex('"')]
            reason = ALLOW.get(("/".join(path.parts[-2:]), value))
            if reason:
                skipped[reason] += 1
            else:
                yield line, value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="*", type=Path)
    paths = parser.parse_args().paths or Path("crates").glob("*/src")
    skipped = Counter()
    count = 0
    for root in paths:
        for path in sorted(root.rglob("*.rs")) if root.is_dir() else [root]:
            for line, literal in scan(path, skipped):
                print(f"{path}:{line}: {literal}")
                count += 1
    print(f"Còn {count} literal. Cho phép {sum(skipped.values())}: {dict(skipped)}")


if __name__ == "__main__":
    main()

