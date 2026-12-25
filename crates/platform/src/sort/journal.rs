//! Sổ giao dịch chống mất điện trong `%LOCALAPPDATA%\Pilune\sap-xep\`, `FlushFileBuffers` ở bước ghi ý định và sau từng file.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use pilune_core::sort::{
    FileId, HistoryEntry, MAX_HISTORY, MAX_HISTORY_DAYS, MoveRecord, RunStatus, Skipped,
};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::FlushFileBuffers;

use super::scan::{now_unix, to_extended};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PlannedMove {
    pub from: String,
    pub to: String,
    pub trash: bool,
    #[serde(default)]
    pub is_dir: bool,
    pub size: u64,
    pub modified: i64,
    pub file_id: FileId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum JournalLine {
    Intent {
        id: String,
        folder: String,
        at: i64,
        auto: bool,
        undo_of: Option<String>,
        planned: Vec<PlannedMove>,
    },
    Mkdir {
        path: String,
    },
    Done {
        #[serde(rename = "move")]
        rec: MoveRecord,
    },
    Skip {
        name: String,
        reason: String,
    },
    Commit {
        status: RunStatus,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct ParsedRun {
    pub entry: HistoryEntry,
    pub planned: Vec<PlannedMove>,
    pub file_path: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct JournalStore {
    pub dir: PathBuf,
}

pub(crate) struct JournalWriter {
    file: File,
}

pub(crate) fn flush_file(file: &mut File) -> io::Result<()> {
    file.flush()?;
    let h = HANDLE(file.as_raw_handle());
    // SAFETY: `h` là handle file đang mở để ghi, `FlushFileBuffers` ép Windows đẩy dữ liệu xuống đĩa.
    unsafe { FlushFileBuffers(h) }.map_err(io::Error::from)
}

impl JournalWriter {
    pub(crate) fn create(
        dir: &Path,
        id: &str,
        folder: &str,
        at: i64,
        auto: bool,
        undo_of: Option<String>,
        planned: Vec<PlannedMove>,
    ) -> io::Result<Self> {
        fs::create_dir_all(to_extended(dir))?;
        let path = dir.join(format!("{id}.jsonl"));
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(to_extended(&path))?;
        let line = JournalLine::Intent {
            id: id.to_string(),
            folder: folder.to_string(),
            at,
            auto,
            undo_of,
            planned,
        };
        write_line(&mut file, &line)?;
        flush_file(&mut file)?;
        Ok(Self { file })
    }

    pub(crate) fn record_mkdir(&mut self, path: &str) -> io::Result<()> {
        write_line(&mut self.file, &JournalLine::Mkdir { path: path.to_string() })?;
        flush_file(&mut self.file)
    }

    pub(crate) fn record_done(&mut self, rec: &MoveRecord) -> io::Result<()> {
        write_line(&mut self.file, &JournalLine::Done { rec: rec.clone() })?;
        flush_file(&mut self.file)
    }

    pub(crate) fn record_skip(&mut self, skip: &Skipped) -> io::Result<()> {
        write_line(
            &mut self.file,
            &JournalLine::Skip { name: skip.name.clone(), reason: skip.reason.clone() },
        )
    }

    pub(crate) fn commit(&mut self, status: RunStatus) -> io::Result<()> {
        write_line(&mut self.file, &JournalLine::Commit { status })?;
        flush_file(&mut self.file)
    }
}

fn write_line(file: &mut File, line: &JournalLine) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(line).map_err(io::Error::other)?;
    bytes.push(b'\n');
    file.write_all(&bytes)
}

pub(crate) fn parse_journal_file(path: &Path) -> Option<ParsedRun> {
    let file = File::open(to_extended(path)).ok()?;
    parse_journal_reader(BufReader::new(file), path.to_path_buf())
}

struct IntentMeta {
    id: String,
    folder: String,
    at: i64,
    auto: bool,
    undo_of: Option<String>,
    planned: Vec<PlannedMove>,
}

pub(crate) fn parse_journal_reader<R: BufRead>(reader: R, file_path: PathBuf) -> Option<ParsedRun> {
    let mut intent: Option<IntentMeta> = None;
    let mut created_dirs = Vec::new();
    let mut moves = Vec::new();
    let mut skipped = Vec::new();
    let mut status = RunStatus::Pending;

    for line in reader.lines() {
        let Ok(raw) = line else {
            // Bỏ qua dòng hỏng (chẳng hạn mất điện làm hỏng UTF-8) để không làm hỏng app.
            continue;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(parsed) = serde_json::from_str::<JournalLine>(trimmed) else {
            continue;
        };
        match parsed {
            JournalLine::Intent { id, folder, at, auto, undo_of, planned } => {
                if intent.is_none() {
                    intent = Some(IntentMeta { id, folder, at, auto, undo_of, planned });
                }
            }
            JournalLine::Mkdir { path } => {
                if !created_dirs.iter().any(|p: &String| p.eq_ignore_ascii_case(&path)) {
                    created_dirs.push(path);
                }
            }
            JournalLine::Done { rec } => moves.push(rec),
            JournalLine::Skip { name, reason } => skipped.push(Skipped { name, reason }),
            JournalLine::Commit { status: s } => status = s,
        }
    }

    let meta = intent?;
    Some(ParsedRun {
        entry: HistoryEntry {
            id: meta.id,
            folder: meta.folder,
            at: meta.at,
            auto: meta.auto,
            undo_of: meta.undo_of,
            status,
            moves,
            created_dirs,
            skipped,
        },
        planned: meta.planned,
        file_path,
    })
}

impl JournalStore {
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub(crate) fn new_run_id(&self, at: i64) -> String {
        // SAFETY: Tạo GUID duy nhất, không cần tham số.
        let guid = unsafe { windows::Win32::System::Com::CoCreateGuid() }
            .map(|g| g.to_u128())
            .unwrap_or(0);
        format!("{at:012}-{:012x}", guid & 0xffff_ffff_ffff)
    }

    pub(crate) fn load_parsed(&self) -> Vec<ParsedRun> {
        let Ok(rd) = fs::read_dir(to_extended(&self.dir)) else {
            return Vec::new();
        };
        let mut runs = Vec::new();
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
                && let Some(run) = parse_journal_file(&p)
            {
                runs.push(run);
            }
        }
        // Sắp mới nhất trước.
        runs.sort_by(|a, b| b.entry.at.cmp(&a.entry.at).then_with(|| b.entry.id.cmp(&a.entry.id)));
        mark_undone_moves(&mut runs);
        runs
    }

    /// Trả về `(lịch sử tối đa 50 lần đã xong, các lần dở dang chờ người dùng quyết định)`.
    pub(crate) fn load_all(&self) -> (Vec<HistoryEntry>, Vec<HistoryEntry>) {
        let runs = self.load_parsed();
        let mut history = Vec::new();
        let mut interrupted = Vec::new();
        for run in runs {
            if run.entry.status == RunStatus::Pending {
                interrupted.push(run.entry);
            } else if history.len() < MAX_HISTORY {
                history.push(run.entry);
            }
        }
        (history, interrupted)
    }

    pub(crate) fn find(&self, run_id: &str) -> Option<ParsedRun> {
        self.load_parsed().into_iter().find(|r| r.entry.id == run_id)
    }

    pub(crate) fn append_commit(&self, path: &Path, status: RunStatus) -> io::Result<()> {
        let mut file = OpenOptions::new().append(true).open(to_extended(path))?;
        // Xuống dòng trước phòng khi dòng cuối trước đó bị cắt dở lúc mất điện.
        file.write_all(b"\n")?;
        write_line(&mut file, &JournalLine::Commit { status })?;
        flush_file(&mut file)
    }

    /// Dọn sổ cũ: giữ tối đa 50 lần đã xong gần nhất và không quá 90 ngày. Không xoá sổ dở dang.
    pub(crate) fn prune(&self) {
        let runs = self.load_parsed();
        let cutoff = now_unix().saturating_sub(MAX_HISTORY_DAYS * 86_400);
        let mut kept_done = 0usize;
        for run in runs {
            if run.entry.status == RunStatus::Pending {
                continue;
            }
            kept_done += 1;
            if kept_done > MAX_HISTORY || (run.entry.at > 0 && run.entry.at < cutoff) {
                let _ = fs::remove_file(to_extended(&run.file_path));
            }
        }
    }
}

/// Đánh dấu `undone = true` cho các file đã được một lần hoàn tác sau đó trả về chỗ cũ.
fn mark_undone_moves(runs: &mut [ParsedRun]) {
    let mut undone_by_orig: HashMap<String, HashSet<String>> = HashMap::new();
    for run in runs.iter() {
        if run.entry.status != RunStatus::Done {
            continue;
        }
        let Some(orig_id) = &run.entry.undo_of else {
            continue;
        };
        let set = undone_by_orig.entry(orig_id.clone()).or_default();
        for m in &run.entry.moves {
            // Trong lần hoàn tác, `m.from` chính là `to` (hoặc `trashed`) của lần gốc.
            set.insert(m.from.to_lowercase());
            set.insert(m.to.to_lowercase());
        }
    }
    for run in runs.iter_mut() {
        let Some(done_set) = undone_by_orig.get(&run.entry.id) else {
            continue;
        };
        for m in &mut run.entry.moves {
            let key = if m.trash && !m.trashed.is_empty() {
                m.trashed.to_lowercase()
            } else {
                m.to.to_lowercase()
            };
            if done_set.contains(&key) || done_set.contains(&m.from.to_lowercase()) {
                m.undone = true;
            }
        }
    }
}
