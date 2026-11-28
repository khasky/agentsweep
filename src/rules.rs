use rusqlite::{Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Risk {
    /// Leftovers nobody reads: deleting them loses nothing.
    Safe,
    /// History or output a person may still want.
    Review,
}

#[derive(Debug)]
pub enum Action {
    /// Delete these paths; then drop directories left empty under `tidy`.
    Remove {
        paths: Vec<PathBuf>,
        tidy: Option<PathBuf>,
    },
    /// Drop rows of threads whose rollout file is gone, then VACUUM.
    PruneCodexHistory { db: PathBuf, rollouts: Vec<PathBuf> },
}

#[derive(Debug)]
pub struct Finding {
    pub title: String,
    pub note: String,
    pub risk: Risk,
    pub bytes: u64,
    pub action: Action,
}

impl Finding {
    pub fn paths(&self) -> Vec<&Path> {
        match &self.action {
            Action::Remove { paths, .. } => paths.iter().map(PathBuf::as_path).collect(),
            Action::PruneCodexHistory { db, .. } => vec![db.as_path()],
        }
    }
}

pub struct Ctx {
    pub home: PathBuf,
    pub keep_days: u64,
    pub cutoff: SystemTime,
}

impl Ctx {
    pub fn new(home: PathBuf, keep_days: u64) -> Self {
        let cutoff = SystemTime::now() - Duration::from_secs(keep_days * 86_400);
        Self {
            home,
            keep_days,
            cutoff,
        }
    }
}

/// Folders that skill installers create for every known agent, usually left empty.
const AGENT_DIRS: &[&str] = &[
    ".adal",
    ".aider-desk",
    ".astrbot",
    ".augment",
    ".autohand",
    ".bob",
    ".codeartsdoer",
    ".codebuddy",
    ".codeium",
    ".codemaker",
    ".codestudio",
    ".commandcode",
    ".continue",
    ".cursor",
    ".factory",
    ".forge",
    ".gemini",
    ".goose",
    ".hermes",
    ".iflow",
    ".inferencesh",
    ".jazz",
    ".junie",
    ".kilocode",
    ".kimi",
    ".kiro",
    ".kode",
    ".lingma",
    ".mcpjam",
    ".moxby",
    ".mux",
    ".neovate",
    ".ona",
    ".openclaw",
    ".opencode",
    ".openhands",
    ".pi",
    ".pochi",
    ".qwen",
    ".reasonix",
    ".roo",
    ".rovodev",
    ".snowflake",
    ".tabnine",
    ".terramind",
    ".trae",
    ".trae-cn",
    ".vibe",
    ".windsurf",
    ".zencoder",
];

pub fn scan(c: &Ctx) -> Vec<Finding> {
    let rules: &[fn(&Ctx) -> Option<Finding>] = &[
        empty_agent_dirs,
        home_bare_repo,
        claude_json_backups,
        claude_sessions,
        claude_file_history,
        claude_mem_orphan,
        codex_old_releases,
        codex_tmp,
        codex_sessions,
        codex_history,
        codex_images,
        codex_config_backups,
    ];
    let mut found: Vec<Finding> = rules.iter().filter_map(|r| r(c)).collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    found
}

#[derive(Default)]
struct Stat {
    bytes: u64,
    files: usize,
    newest: Option<SystemTime>,
}

/// Size, file count and newest mtime under `p`, never following links or junctions.
fn stat(p: &Path) -> Stat {
    let mut s = Stat::default();
    let Ok(md) = fs::symlink_metadata(p) else {
        return s;
    };
    s.newest = md.modified().ok();
    if md.is_dir() {
        for e in children(p) {
            let sub = stat(&e);
            s.bytes += sub.bytes;
            s.files += sub.files;
            s.newest = s.newest.max(sub.newest);
        }
    } else {
        s.bytes = md.len();
        s.files = 1;
    }
    s
}

fn children(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn is_old(c: &Ctx, s: &Stat) -> bool {
    s.newest.is_some_and(|t| t < c.cutoff)
}

/// Every regular file under `root`, recursively.
fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in children(root) {
        match fs::symlink_metadata(&p) {
            Ok(md) if md.is_dir() => out.extend(files_under(&p)),
            Ok(md) if md.is_file() => out.push(p),
            _ => {}
        }
    }
    out
}

/// Entries of `dir` whose whole tree is older than the cutoff.
fn old_children(c: &Ctx, dir: &Path, keep: impl Fn(&str) -> bool) -> (Vec<PathBuf>, u64) {
    let mut paths = Vec::new();
    let mut bytes = 0;
    for p in children(dir) {
        if keep(&name(&p)) {
            continue;
        }
        let s = stat(&p);
        if is_old(c, &s) {
            bytes += s.bytes;
            paths.push(p);
        }
    }
    (paths, bytes)
}

fn old_files(c: &Ctx, root: &Path) -> (Vec<PathBuf>, u64) {
    let mut paths = Vec::new();
    let mut bytes = 0;
    for p in files_under(root) {
        let s = stat(&p);
        if is_old(c, &s) {
            bytes += s.bytes;
            paths.push(p);
        }
    }
    (paths, bytes)
}

fn remove(
    title: String,
    risk: Risk,
    paths: Vec<PathBuf>,
    bytes: u64,
    tidy: Option<PathBuf>,
) -> Option<Finding> {
    if paths.is_empty() {
        return None;
    }
    let note = format!("{} item(s)", paths.len());
    Some(Finding {
        title,
        note,
        risk,
        bytes,
        action: Action::Remove { paths, tidy },
    })
}

fn older_than(c: &Ctx) -> String {
    format!("older than {} day(s)", c.keep_days)
}

fn empty_agent_dirs(c: &Ctx) -> Option<Finding> {
    let paths: Vec<PathBuf> = AGENT_DIRS
        .iter()
        .map(|d| c.home.join(d))
        .filter(|p| p.is_dir() && stat(p).files == 0)
        .collect();
    remove(
        "Empty agent folders in home".into(),
        Risk::Safe,
        paths,
        0,
        None,
    )
}

/// A `git init --bare` run by mistake in the home folder, holding no objects.
fn home_bare_repo(c: &Ctx) -> Option<Finding> {
    let config = fs::read_to_string(c.home.join("config")).unwrap_or_default();
    let is_bare = c.home.join("HEAD").is_file() && config.contains("bare = true");
    if !is_bare || stat(&c.home.join("objects")).files != 0 {
        return None;
    }
    let paths: Vec<PathBuf> = [
        "HEAD",
        "config",
        "description",
        "hooks",
        "info",
        "objects",
        "refs",
    ]
    .iter()
    .map(|n| c.home.join(n))
    .filter(|p| p.exists())
    .collect();
    let bytes = paths.iter().map(|p| stat(p).bytes).sum();
    remove(
        "Empty bare git repository in home".into(),
        Risk::Safe,
        paths,
        bytes,
        None,
    )
}

fn claude_json_backups(c: &Ctx) -> Option<Finding> {
    let (paths, bytes) = old_children(c, &c.home, |n| !n.starts_with(".claude.json."));
    remove(
        format!(
            "Claude Code .claude.json backups and temp copies {}",
            older_than(c)
        ),
        Risk::Safe,
        paths,
        bytes,
        None,
    )
}

fn claude_sessions(c: &Ctx) -> Option<Finding> {
    let mut paths = Vec::new();
    let mut bytes = 0;
    for project in children(&c.home.join(".claude/projects")) {
        // `memory` holds the agent's saved memories, not session history.
        let (p, b) = old_children(c, &project, |n| n == "memory");
        paths.extend(p);
        bytes += b;
    }
    remove(
        format!("Claude Code session transcripts {}", older_than(c)),
        Risk::Review,
        paths,
        bytes,
        None,
    )
}

fn claude_file_history(c: &Ctx) -> Option<Finding> {
    let (paths, bytes) = old_children(c, &c.home.join(".claude/file-history"), |_| false);
    remove(
        format!("Claude Code file-edit history {}", older_than(c)),
        Risk::Review,
        paths,
        bytes,
        None,
    )
}

/// claude-mem data left behind after the plugin was uninstalled.
fn claude_mem_orphan(c: &Ctx) -> Option<Finding> {
    let dir = c.home.join(".claude-mem");
    let installed = fs::read_to_string(c.home.join(".claude/plugins/installed_plugins.json"))
        .unwrap_or_default();
    if !dir.is_dir() || installed.contains("claude-mem") {
        return None;
    }
    let bytes = stat(&dir).bytes;
    remove(
        "claude-mem data (plugin not installed)".into(),
        Risk::Review,
        vec![dir],
        bytes,
        None,
    )
}

fn codex_old_releases(c: &Ctx) -> Option<Finding> {
    let standalone = c.home.join(".codex/packages/standalone");
    // Without a readable `current` link we cannot tell which release is live.
    let current = name(&fs::read_link(standalone.join("current")).ok()?);
    let mut paths = Vec::new();
    let mut bytes = 0;
    for p in children(&standalone.join("releases")) {
        if name(&p) != current {
            bytes += stat(&p).bytes;
            paths.push(p);
        }
    }
    remove(
        format!("Old Codex releases (keeping {current})"),
        Risk::Safe,
        paths,
        bytes,
        None,
    )
}

fn codex_tmp(c: &Ctx) -> Option<Finding> {
    let (paths, bytes) = old_children(c, &c.home.join(".codex/.tmp"), |_| false);
    remove(
        format!("Codex temp files {}", older_than(c)),
        Risk::Safe,
        paths,
        bytes,
        None,
    )
}

fn codex_sessions(c: &Ctx) -> Option<Finding> {
    let root = c.home.join(".codex/sessions");
    let (paths, bytes) = old_files(c, &root);
    remove(
        format!("Codex sessions {}", older_than(c)),
        Risk::Review,
        paths,
        bytes,
        Some(root),
    )
}

fn codex_images(c: &Ctx) -> Option<Finding> {
    let root = c.home.join(".codex/generated_images");
    let (paths, bytes) = old_files(c, &root);
    remove(
        format!("Codex generated images {}", older_than(c)),
        Risk::Review,
        paths,
        bytes,
        Some(root),
    )
}

fn codex_config_backups(c: &Ctx) -> Option<Finding> {
    let (paths, bytes) = old_children(c, &c.home.join(".codex"), |n| !n.contains(".bak"));
    remove(
        "Codex config backups (*.bak*)".into(),
        Risk::Review,
        paths,
        bytes,
        None,
    )
}

fn codex_rollout_dirs(c: &Ctx) -> Vec<PathBuf> {
    vec![
        c.home.join(".codex/sessions"),
        c.home.join(".codex/archived_sessions"),
    ]
}

/// Thread id from a rollout file name: `rollout-<timestamp>-<uuid>.jsonl`.
fn thread_id(p: &Path) -> Option<String> {
    let n = name(p);
    let stem = n.strip_suffix(".jsonl")?;
    let id = stem.get(stem.len().checked_sub(36)?..)?;
    (id.len() == 36 && id.chars().all(|ch| ch.is_ascii_hexdigit() || ch == '-')).then(|| id.into())
}

fn rollout_ids(dirs: &[PathBuf], cutoff: Option<SystemTime>) -> HashSet<String> {
    dirs.iter()
        .flat_map(|d| files_under(d))
        .filter(|p| cutoff.is_none_or(|t| stat(p).newest.is_some_and(|m| m >= t)))
        .filter_map(|p| thread_id(&p))
        .collect()
}

fn codex_history_db(c: &Ctx) -> Option<PathBuf> {
    children(&c.home.join(".codex")).into_iter().find(|p| {
        let n = name(p);
        n.starts_with("thread_history_") && n.ends_with(".sqlite")
    })
}

/// Codex keeps a SQLite projection of every thread; it outlives deleted rollouts.
/// The estimate assumes the "Codex sessions" cleanup runs in the same pass.
fn codex_history(c: &Ctx) -> Option<Finding> {
    let db = codex_history_db(c)?;
    let rollouts = codex_rollout_dirs(c);
    let keep = rollout_ids(&rollouts, Some(c.cutoff));
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut stmt = conn
        .prepare("SELECT thread_id, count(*) FROM thread_items GROUP BY thread_id")
        .ok()?;
    let counts: HashMap<String, u64> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))
        .ok()?
        .collect::<Result<_, _>>()
        .ok()?;
    let total: u64 = counts.values().sum();
    let dropped: u64 = counts
        .iter()
        .filter(|(id, _)| !keep.contains(*id))
        .map(|(_, n)| n)
        .sum();
    let threads = counts.keys().filter(|id| !keep.contains(*id)).count();
    if threads == 0 || total == 0 {
        return None;
    }
    let size: u64 = [db.clone(), db.with_extension("sqlite-wal")]
        .iter()
        .map(|p| stat(p).bytes)
        .sum();
    Some(Finding {
        title: "Codex thread history of deleted sessions (SQLite)".into(),
        note: format!("{threads} thread(s), size is an estimate"),
        risk: Risk::Review,
        bytes: size * dropped / total,
        action: Action::PruneCodexHistory { db, rollouts },
    })
}

#[derive(Default, Debug)]
pub struct Report {
    pub removed: usize,
    pub failed: Vec<(PathBuf, String)>,
}

/// Runs one finding. Every path must sit inside `home`: anything else is refused.
pub fn clean(home: &Path, f: &Finding, report: &mut Report) {
    match &f.action {
        Action::Remove { paths, tidy } => {
            for p in paths {
                match remove_path(home, p) {
                    Ok(()) => report.removed += 1,
                    Err(e) => report.failed.push((p.clone(), e.to_string())),
                }
            }
            if let Some(root) = tidy {
                remove_empty_dirs(root);
            }
        }
        Action::PruneCodexHistory { db, rollouts } => match prune_history(db, rollouts) {
            Ok(n) => report.removed += n,
            Err(e) => report.failed.push((db.clone(), e.to_string())),
        },
    }
}

fn remove_path(home: &Path, p: &Path) -> io::Result<()> {
    if !p.starts_with(home) || p == home {
        return Err(io::Error::other("outside the home folder, refused"));
    }
    let md = fs::symlink_metadata(p)?;
    if md.is_symlink() {
        // A link to a directory is removed as a directory entry on Windows.
        fs::remove_file(p).or_else(|_| fs::remove_dir(p))
    } else if md.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

/// Removes empty directories below `root`, keeping `root` itself.
fn remove_empty_dirs(root: &Path) {
    for p in children(root) {
        if fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
            remove_empty_dirs(&p);
            let _ = fs::remove_dir(&p); // fails while not empty, which is the point
        }
    }
}

fn prune_history(db: &Path, rollouts: &[PathBuf]) -> rusqlite::Result<usize> {
    if !rollouts.iter().any(|d| d.is_dir()) {
        // No rollout folder means a wrong layout, not "every thread is gone".
        return Err(rusqlite::Error::InvalidPath(db.to_path_buf()));
    }
    let keep = rollout_ids(rollouts, None);
    let mut conn = Connection::open(db)?;
    let tables: Vec<String> = conn
        .prepare(
            "SELECT m.name FROM sqlite_master m JOIN pragma_table_info(m.name) c \
             WHERE m.type = 'table' AND c.name = 'thread_id'",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let tx = conn.transaction()?;
    tx.execute_batch("CREATE TEMP TABLE keep_ids(id TEXT PRIMARY KEY)")?;
    for id in &keep {
        tx.execute("INSERT OR IGNORE INTO keep_ids VALUES (?1)", [id])?;
    }
    let mut removed = 0;
    for t in &tables {
        let sql = format!(
            "DELETE FROM \"{}\" WHERE thread_id NOT IN (SELECT id FROM keep_ids)",
            t.replace('"', "\"\"")
        );
        removed += tx.execute(&sql, [])?;
    }
    tx.commit()?;
    conn.execute_batch("VACUUM")?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, FileTimes};

    fn write(p: &Path, bytes: usize, age_days: u64) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![b'x'; bytes]).unwrap();
        let t = SystemTime::now() - Duration::from_secs(age_days * 86_400);
        File::options()
            .write(true)
            .open(p)
            .unwrap()
            .set_times(FileTimes::new().set_modified(t))
            .unwrap();
    }

    fn find<'a>(f: &'a [Finding], title: &str) -> Option<&'a Finding> {
        f.iter().find(|x| x.title.starts_with(title))
    }

    #[test]
    fn scans_and_cleans_agent_leftovers() {
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        let old = "rollout-2026-01-01T00-00-00-01a00000-0000-7000-8000-000000000001.jsonl";
        let new = "rollout-2026-01-02T00-00-00-01a00000-0000-7000-8000-000000000002.jsonl";
        fs::create_dir_all(h.join(".roo")).unwrap();
        fs::create_dir_all(h.join(".kiro/skills")).unwrap();
        write(&h.join(".vibe/keep.txt"), 1, 0);
        write(&h.join(".codex/sessions/2026/01/01").join(old), 100, 10);
        write(&h.join(".codex/sessions/2026/01/02").join(new), 50, 0);
        write(&h.join(".claude/projects/p/old.jsonl"), 30, 10);
        write(&h.join(".claude/projects/p/new.jsonl"), 30, 0);
        write(&h.join(".claude/projects/p/memory/MEMORY.md"), 5, 10);
        write(&h.join(".claude.json.bak.1"), 7, 10);
        write(&h.join(".claude.json"), 7, 10);

        let db = h.join(".codex/thread_history_1.sqlite");
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE thread_items(thread_id TEXT, item_json TEXT);
             CREATE TABLE thread_turns(thread_id TEXT);
             INSERT INTO thread_items VALUES
               ('01a00000-0000-7000-8000-000000000001','a'),
               ('01a00000-0000-7000-8000-000000000001','b'),
               ('01a00000-0000-7000-8000-000000000002','c');
             INSERT INTO thread_turns VALUES ('01a00000-0000-7000-8000-000000000001');",
        )
        .unwrap();
        drop(conn);

        let c = Ctx::new(h.to_path_buf(), 1);
        let found = scan(&c);

        let agents = find(&found, "Empty agent folders").unwrap();
        assert_eq!(agents.paths(), vec![h.join(".kiro"), h.join(".roo")]);
        assert_eq!(find(&found, "Codex sessions").unwrap().bytes, 100);
        let claude = find(&found, "Claude Code session").unwrap();
        assert_eq!(claude.paths(), vec![h.join(".claude/projects/p/old.jsonl")]);
        assert_eq!(
            find(&found, "Claude Code .claude.json").unwrap().paths(),
            vec![h.join(".claude.json.bak.1")]
        );
        assert!(
            find(&found, "Codex thread history")
                .unwrap()
                .note
                .starts_with("1 thread")
        );

        // Removals first, then the history prune that depends on them.
        let mut report = Report::default();
        let (prunes, removes): (Vec<_>, Vec<_>) = found
            .iter()
            .partition(|f| matches!(f.action, Action::PruneCodexHistory { .. }));
        for f in removes.into_iter().chain(prunes) {
            clean(h, f, &mut report);
        }
        assert!(report.failed.is_empty(), "{:?}", report.failed);

        assert!(!h.join(".roo").exists() && h.join(".vibe/keep.txt").exists());
        assert!(!h.join(".codex/sessions/2026/01/01").exists());
        assert!(h.join(".codex/sessions/2026/01/02").join(new).exists());
        assert!(h.join(".claude/projects/p/memory/MEMORY.md").exists());
        assert!(h.join(".claude.json").exists());
        let conn = Connection::open(&db).unwrap();
        let ids: Vec<String> = conn
            .prepare(
                "SELECT thread_id FROM thread_items UNION ALL SELECT thread_id FROM thread_turns",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            ids,
            vec!["01a00000-0000-7000-8000-000000000002".to_string()]
        );
    }

    #[test]
    fn refuses_paths_outside_home() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let f = Finding {
            title: "x".into(),
            note: String::new(),
            risk: Risk::Safe,
            bytes: 0,
            action: Action::Remove {
                paths: vec![outside.path().to_path_buf(), tmp.path().to_path_buf()],
                tidy: None,
            },
        };
        let mut report = Report::default();
        clean(tmp.path(), &f, &mut report);
        assert_eq!(report.failed.len(), 2);
        assert!(outside.path().exists() && tmp.path().exists());
    }
}
