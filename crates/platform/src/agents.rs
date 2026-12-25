//! Trạng thái agent đọc từ cơ sở dữ liệu của T3 Code, chỉ đọc.

use crate::worker::{PollHandle, Worker};
use pilune_core::{
    agents::display,
    data::{Agent, AgentState},
    msg::{Emit, Event},
};
use rusqlite::{Connection, OpenFlags};
use std::{env, fs, path::Path, time::Duration};
use windows::{
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    core::{HSTRING, PCWSTR, w},
};

pub struct T3 {
    _poll: PollHandle,
    dir: std::path::PathBuf,
}

impl T3 {
    pub fn start(worker: &Worker, emit: Emit) -> Option<Self> {
        let dir = env::home_dir()?.join(".t3/userdata");
        let db = dir.join("statev2.sqlite");
        if !db.is_file() {
            emit(Event::Agents(None));
            return None;
        }
        let wal = dir.join("statev2.sqlite-wal");
        let mut last = None;
        let mut previous = None;
        let poll = worker.every(1, move || {
            let stamp = (stamp(&db), stamp(&wal));
            if last == Some(stamp) {
                return;
            }
            let rows = read(&db);
            // Nếu SQLite đang bận, thử lại ở nhịp kế tiếp.
            if let Err(rusqlite::Error::SqliteFailure(e, _)) = &rows
                && matches!(
                    e.code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                )
            {
                return;
            }
            last = Some(stamp);
            publish(&mut previous, rows.ok(), &emit);
        });
        Some(Self { dir, _poll: poll })
    }

    pub fn open(&self, thread: &str) {
        let Ok(environment) = fs::read_to_string(self.dir.join("environment-id")) else {
            return;
        };
        let Some(uri) = link(environment.trim(), thread) else {
            return;
        };
        let uri = HSTRING::from(uri);
        // SAFETY: URI UTF-16 còn sống suốt lời gọi, hai thành phần đã được kiểm tra.
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &uri,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
    }
}

fn publish(previous: &mut Option<Option<Vec<Agent>>>, rows: Option<Vec<Agent>>, emit: &Emit) {
    if previous.as_ref() != Some(&rows) {
        *previous = Some(rows.clone());
        emit(Event::Agents(rows));
    }
}

fn link(environment: &str, id: &str) -> Option<String> {
    for part in [environment, id] {
        if part.is_empty()
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
        {
            return None;
        }
    }
    Some(format!("t3code://threads/{environment}/{id}"))
}

fn stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = path.metadata().ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn read(path: &Path) -> rusqlite::Result<Vec<Agent>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_millis(50))?;
    query(&db)
}

fn query(db: &Connection) -> rusqlite::Result<Vec<Agent>> {
    let mut stmt = db.prepare("
    WITH pending AS (
        SELECT thread_id,kind,created_at,
               row_number() OVER(PARTITION BY thread_id ORDER BY kind,created_at) AS pos
        FROM orchestration_v2_projection_runtime_requests
        WHERE (resolved_at IS NULL OR resolved_at='') AND kind IN ('command','user_input')
    )
    SELECT t.thread_id,t.title,coalesce(j.title,''),
           coalesce(json_extract(t.payload_json,'$.modelSelection.instanceId'),r.provider,''),
           coalesce(json_extract(t.payload_json,'$.modelSelection.model'),''),
           json_extract(t.payload_json,'$.lineage.parentThreadId') IS NOT NULL,
           coalesce(p.kind,r.status),unixepoch(coalesce(p.created_at,r.completed_at,r.requested_at))
    FROM orchestration_v2_projection_threads t
    JOIN orchestration_v2_projection_runs r ON r.thread_id=t.thread_id AND r.ordinal=(
        SELECT max(ordinal) FROM orchestration_v2_projection_runs WHERE thread_id=t.thread_id)
    LEFT JOIN pending p ON p.thread_id=t.thread_id AND p.pos=1
    LEFT JOIN projection_projects j ON j.project_id=t.project_id
    WHERE t.archived_at IS NULL AND t.deleted_at IS NULL AND
        (p.kind IS NOT NULL OR r.status='running' OR
         (r.status IN ('completed','failed') AND unixepoch(r.completed_at)>=unixepoch()-1800))
    ORDER BY t.thread_id")?;
    stmt.query_map([], |r| {
        let (tool, name) = display(&r.get::<_, String>(3)?, &r.get::<_, String>(4)?);
        let state = match r.get::<_, String>(6)?.as_str() {
            "command" => AgentState::WaitingCommand,
            "user_input" => AgentState::WaitingInput,
            "running" => AgentState::Running,
            "completed" => AgentState::Done,
            _ => AgentState::Failed,
        };
        Ok(Agent {
            id: r.get(0)?,
            title: r.get(1)?,
            project: r.get(2)?,
            tool,
            name,
            child: r.get(5)?,
            state,
            since: r.get(7)?,
        })
    })?
    .collect()
}

#[cfg(test)]
#[path = "../tests/agents/check.rs"]
mod tests;
