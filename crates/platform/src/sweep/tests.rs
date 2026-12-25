use super::*;
use std::{
    fs::{self, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::Command,
};
struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        // SAFETY: tạo tên duy nhất cho cây test.
        let p = std::env::temp_dir().join(format!(
            "Pilune-test-{:032x}",
            // SAFETY: tạo GUID không cần tham số.
            unsafe { windows::Win32::System::Com::CoCreateGuid() }
                .unwrap()
                .to_u128()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn dir(&self, n: &str) -> PathBuf {
        let p = self.0.join(n);
        fs::create_dir_all(&p).unwrap();
        p
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn junction(link: &Path, dest: &Path) {
    assert!(
        Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(link)
            .arg(dest)
            .output()
            .unwrap()
            .status
            .success()
    )
}
fn walk(root: &Root, delete: bool) -> Row {
    let mut r = Row::default();
    root.walk(delete, &Default::default(), &mut r);
    r
}
#[test]
fn junction_and_swap() {
    let t = Tree::new();
    let inner = t.dir(r"cache\sub");
    let outside = t.dir("other");
    let alias = t.0.join("alias");
    junction(&alias, &t.0.join("cache"));
    junction(&alias.join("link"), &outside);
    let keep = outside.join("data");
    fs::write(&keep, b"keep").unwrap();
    fs::write(inner.join("old"), b"old").unwrap();
    let root = Root::new(&alias, false, &[]).unwrap();
    assert_eq!(walk(&root, false).bytes, 3);
    fs::rename(&inner, t.0.join("old")).unwrap();
    junction(&inner, &outside);
    assert_eq!(walk(&root, true).bytes, 0);
    assert!(keep.exists());
    assert!(alias.join("link").exists());
    fs::rename(t.0.join("cache"), t.0.join("moved")).unwrap();
    junction(&t.0.join("cache"), &outside);
    assert_eq!(walk(&root, true).bytes, 0);
    assert!(keep.exists());
}
#[test]
fn readonly_locked_long_unicode_age_and_exclusions() {
    let t = Tree::new();
    let p = t.dir("cache");
    let long = t
        .dir(&format!("cache/{}", "abcdefghij/".repeat(28)))
        .join("dữ liệu 🚀.tmp");
    fs::write(&long, b"ok").unwrap();
    let mut perm = fs::metadata(&long).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&long, perm).unwrap();
    let busy = p.join("busy");
    fs::write(&busy, b"busy").unwrap();
    let _lock = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&busy)
        .unwrap();
    let skip = t.dir("cache/skip");
    fs::write(skip.join("x"), b"keep").unwrap();
    let fresh = Root::new(&p, true, &[]).unwrap();
    assert_eq!(walk(&fresh, true).bytes, 0);
    assert!(long.exists());
    let root = Root::new(&p, false, &[skip.display().to_string()]).unwrap();
    // File nhỏ không thử mở lúc quét nên vẫn tính cả file đang bận, tới lúc dọn mới giữ lại.
    assert_eq!(walk(&root, false).bytes, 6);
    assert_eq!(walk(&root, true).bytes, 2);
    assert!(!long.exists() && busy.exists() && skip.join("x").exists());
    assert!(
        Root::new(
            &PathBuf::from(std::env::var_os("USERPROFILE").unwrap()),
            false,
            &[]
        )
        .is_none()
    )
}
#[test]
fn a_big_busy_file_is_left_out_of_the_scan() {
    let t = Tree::new();
    let p = t.dir("cache");
    let big = p.join("data");
    fs::write(&big, vec![1; 2 << 20]).unwrap();
    let root = Root::new(&p, false, &[]).unwrap();
    assert_eq!(walk(&root, false).bytes, 2 << 20);
    let _lock = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&big)
        .unwrap();
    assert_eq!(walk(&root, false).bytes, 0);
    assert_eq!(walk(&root, false).kept, 2 << 20);
}
/// App bung ra Temp rồi chạy từ đó: file phụ không bị khoá nhưng xoá đi là app hỏng.
#[test]
fn temp_folder_of_a_running_program_is_kept_whole() {
    let t = Tree::new();
    let p = t.dir("temp");
    for n in ["running", "closed"] {
        let d = t.dir(&format!("temp/{n}"));
        fs::copy(
            r"C:\Windows\System32\ping.exe".replace("C:", &crate::widgets::disks::system_drive()),
            d.join("app.exe"),
        )
        .unwrap();
        fs::write(d.join("data.txt"), b"abc").unwrap();
    }
    let mut child = Command::new(p.join("running/app.exe"))
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut root = Root::new(&p, true, &[]).unwrap();
    root.set_before(std::time::SystemTime::now() + Duration::from_secs(5));
    let found = walk(&root, false).files;
    let gone = walk(&root, true).files;
    let kept = p.join("running/data.txt").exists();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(kept);
    assert_eq!((found, gone), (2, 2));
    assert!(!p.join("closed").exists());
}
#[test]
fn project_checks_tracked_and_open() {
    let t = Tree::new();
    let p = &t.0;
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(p)
                .output()
                .unwrap()
                .status
                .success()
        )
    };
    git(&["init"]);
    t.dir("target");
    fs::write(p.join("target/CACHEDIR.TAG"), b"test").unwrap();
    fs::write(p.join(".gitignore"), b"target/\n").unwrap();
    git(&["add", "-f", "target/CACHEDIR.TAG"]);
    t.dir(".git/logs");
    fs::write(p.join(".git/logs/HEAD"), b"test").unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(86400 * 31);
    for f in ["index", "HEAD", "logs/HEAD"] {
        OpenOptions::new()
            .write(true)
            .open(p.join(".git").join(f))
            .unwrap()
            .set_modified(old)
            .unwrap()
    }
    let ok = |current| catalog::project_ok(p, "target", 30, current, &Default::default());
    assert!(!ok(None));
    git(&["rm", "--cached", "target/CACHEDIR.TAG"]);
    OpenOptions::new()
        .write(true)
        .open(p.join(".git/index"))
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert!(ok(None));
    assert!(!ok(p.to_str()))
}
#[test]
#[ignore]
fn measure_scan() {
    let start = Instant::now();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut session = Session::default();
    session.ask(
        Ask::Scan(1, Default::default(), vec![]),
        Arc::new(move |ev| {
            if let Event::Sweep(b) = ev {
                let _ = tx.send(b);
            }
        }),
        None,
    );
    let (mut files, mut bytes) = (0, 0);
    loop {
        let b = rx.recv_timeout(Duration::from_secs(600)).unwrap();
        for r in b.rows {
            println!("{:>6} ms · {} · {} file", start.elapsed().as_millis(), r.name, r.files);
            files += r.files;
            bytes += r.bytes
        }
        if b.done {
            break;
        }
    }
    use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    // SAFETY: đọc bộ đếm của chính test.
    unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut mem,
            size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
    }
    .unwrap();
    println!(
        "files={files} bytes={bytes} ms={} peak={}",
        start.elapsed().as_millis(),
        mem.PeakWorkingSetSize
    )
}
