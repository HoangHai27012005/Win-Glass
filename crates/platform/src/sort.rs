//! Nguồn sắp xếp file trên Windows: quét thư mục, chuyển file bằng handle, sổ giao dịch, hoàn tác và theo dõi bất đồng bộ.

pub(crate) mod exec;
pub(crate) mod journal;
pub(crate) mod scan;
pub(crate) mod watch;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pilune_core::msg::{Emit, Event};
use pilune_core::sort::{Ask, Batch, SortConfig, format_toml, parse_toml};

use exec::{ExecOpts, ShellTrash, Trash, execute_plan, execute_recover, execute_undo};
use journal::JournalStore;
use scan::{Protected, default_folders, drive_watchable, home_dir, scan_folder_with, to_extended};
use watch::{WatchHandle, WatchPace};

pub struct Session {
    config_path: PathBuf,
    store: JournalStore,
    move_lock: Arc<Mutex<()>>,
    watcher: Option<WatchHandle>,
    trash: Arc<dyn Trash>,
    prot: Protected,
}

impl Session {
    /// Khởi tạo phiên sắp xếp file: đọc `sap-xep.toml`, kiểm tra sổ dở dang, chỉ bật luồng theo dõi nếu có thư mục bật `watch`.
    pub fn start(config_path: PathBuf, journal_dir: PathBuf, emit: Emit) -> Self {
        let mut session = Self {
            config_path,
            store: JournalStore::new(journal_dir),
            move_lock: Arc::new(Mutex::new(())),
            watcher: None,
            trash: Arc::new(ShellTrash),
            prot: Protected::system(),
        };
        session.ask(Ask::Load, emit);
        session
    }

    pub fn ask(&mut self, a: Ask, emit: Emit) {
        match a {
            Ask::Load => {
                let config = load_config(&self.config_path);
                let notices = initial_watch_notices(&config);
                self.sync_watcher(&config, emit.clone());
                let store = self.store.clone();
                crate::worker::aside(move || {
                    store.prune();
                    let (history, interrupted) = store.load_all();
                    emit(Event::Sort(Batch::Loaded {
                        config,
                        history,
                        interrupted,
                        notices,
                    }));
                });
            }
            Ask::SaveConfig(cfg) => {
                self.sync_watcher(&cfg, emit.clone());
                let path = self.config_path.clone();
                crate::worker::aside(move || {
                    if let Err(e) = save_config(&path, &cfg) {
                        emit(Event::Sort(Batch::Error {
                            generation: 0,
                            message: format!("Không lưu được luật sắp xếp: {e}"),
                        }));
                    }
                });
            }
            Ask::Scan { generation, folder, ignore } => {
                let prot = self.prot.clone();
                crate::worker::aside(move || {
                    let home = home_dir();
                    match scan_folder_with(&folder, &ignore, &home, &prot) {
                        Ok(plan) => emit(Event::Sort(Batch::Scanned {
                            generation,
                            plan: Some(plan),
                            error: None,
                        })),
                        Err(err) => emit(Event::Sort(Batch::Scanned {
                            generation,
                            plan: None,
                            error: Some(err),
                        })),
                    }
                });
            }
            Ask::Apply { generation, plan, selected_ids } => {
                let store = self.store.clone();
                let lock = self.move_lock.clone();
                let trash = self.trash.clone();
                crate::worker::aside(move || {
                    let _guard = lock.lock().unwrap();
                    match execute_plan(&plan, &selected_ids, false, &store, trash.as_ref(), ExecOpts::default()) {
                        Ok(entry) => {
                            let (history, _) = store.load_all();
                            emit(Event::Sort(Batch::Applied {
                                generation,
                                entry,
                                auto: false,
                                history,
                            }));
                        }
                        Err(message) => emit(Event::Sort(Batch::Error { generation, message })),
                    }
                });
            }
            Ask::Undo { generation, run_id, only_to } => {
                let store = self.store.clone();
                let lock = self.move_lock.clone();
                crate::worker::aside(move || {
                    let _guard = lock.lock().unwrap();
                    match execute_undo(&run_id, only_to.as_deref(), &store, ExecOpts::default()) {
                        Ok(entry) => {
                            let (history, _) = store.load_all();
                            emit(Event::Sort(Batch::Applied {
                                generation,
                                entry,
                                auto: false,
                                history,
                            }));
                        }
                        Err(message) => emit(Event::Sort(Batch::Error { generation, message })),
                    }
                });
            }
            Ask::Recover { generation, run_id, rollback } => {
                let store = self.store.clone();
                let lock = self.move_lock.clone();
                crate::worker::aside(move || {
                    let _guard = lock.lock().unwrap();
                    match execute_recover(&run_id, rollback, &store) {
                        Ok(entry) => {
                            let (history, _) = store.load_all();
                            emit(Event::Sort(Batch::Recovered {
                                generation,
                                run_id,
                                entry: Some(entry),
                                history,
                                error: None,
                            }));
                        }
                        Err(err) => {
                            let (history, _) = store.load_all();
                            emit(Event::Sort(Batch::Recovered {
                                generation,
                                run_id,
                                entry: None,
                                history,
                                error: Some(err),
                            }));
                        }
                    }
                });
            }
        }
    }

    fn sync_watcher(&mut self, cfg: &SortConfig, emit: Emit) {
        // Dừng luồng cũ trước (nếu có); không có thư mục nào bật `watch` thì không khởi tạo luồng nào.
        self.watcher = None;
        if !cfg.folders.iter().any(|f| f.watch) {
            return;
        }
        self.watcher = WatchHandle::start(
            cfg.folders.clone(),
            cfg.ignore.clone(),
            home_dir(),
            self.store.clone(),
            self.move_lock.clone(),
            self.trash.clone(),
            self.prot.clone(),
            WatchPace::default(),
            emit,
        );
    }
}

fn load_config(path: &Path) -> SortConfig {
    match fs::read_to_string(to_extended(path)) {
        Ok(text) if !text.trim().is_empty() => parse_toml(&text),
        _ => SortConfig {
            ignore: Vec::new(),
            folders: default_folders(),
            broken: Vec::new(),
        },
    }
}

fn save_config(path: &Path, cfg: &SortConfig) -> std::io::Result<()> {
    // Nếu cả file gốc đang có lỗi cú pháp TOML toàn cục thì không ghi đè làm mất chữ của người dùng.
    if cfg.broken.iter().any(|b| b.folder.is_none()) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(to_extended(parent))?;
    }
    let text = format_toml(cfg);
    let tmp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut f = File::create_new(to_extended(&tmp))?;
    let res = (|| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(to_extended(&tmp), to_extended(path))
    })();
    if res.is_err() {
        let _ = fs::remove_file(to_extended(&tmp));
    }
    res
}

fn initial_watch_notices(cfg: &SortConfig) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for f in &cfg.folders {
        if f.watch
            && let Err(msg) = drive_watchable(Path::new(&f.path))
        {
            out.insert(f.path.clone(), msg);
        }
    }
    out
}
