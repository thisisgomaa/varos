//! Varos: `vectorcraft-cli run --live` works in the open Varos, without an MCP client.
//!
//! The steps go through the same [`Backend`] an MCP server attaches with
//! ([`crate::VarosAttach`]: the private endpoint file, the server's proof, the token on every
//! line), so the app treats them as any agent's: the same board, revision and file guards, the
//! same presence on the canvas and the same names in the History panel.
//!
//! The run's board is always explicit. The protocol has no default board (never the tab in front),
//! so [`Live`] works on the board it was given ([`Live::on_board`]), on the one that holds a file
//! ([`Live::open`]) or on the one its own step made ([`OPENERS`]), and refuses a step with none.
//! The app wants the board's revision for whatever writes a file; [`Live`] gives the one the run
//! last read, so a board somebody else changed since is not written (`stale_revision`).

use std::path::Path;

use serde_json::{Value, json};
use varos_agents::actor::{DEFAULT_LABEL, sanitize_label};
use varos_agents::boards::{self, BOARD_NOT_FOUND, BOARD_REQUIRED, STALE_REVISION, error};

use crate::backend::Backend;

/// Commands that make or open a board at once and answer which: the run goes on in that board.
pub const OPENERS: &[&str] = &["file.new", "file.newBoard", "document.open", "file.newFromTemplate"];

/// How a CLI run names itself: the agent's label, made safe to draw ("Agent" when it gives none).
pub fn agent_name(name: Option<&str>) -> String {
    sanitize_label(name.unwrap_or(DEFAULT_LABEL))
}

/// The open boards (`varos.boards`), asked as the agent `name`.
pub fn list_boards(backend: &mut dyn Backend, name: &str) -> Result<Value, String> {
    backend.set_client(&json!({"name": "vectorcraft-cli", "title": name}));
    backend.set_target(Some(Value::Null))?;
    backend.call(boards::LIST, json!({}))
}

/// One CLI run in the open Varos.
pub struct Live {
    backend: Box<dyn Backend>,
    /// The open boards when the run began.
    boards: Vec<Value>,
    /// The board the next step acts on, and the revision of it the run last read.
    board: Option<String>,
    revision: Option<u64>,
    /// The next step runs only if the board is still at `revision` (`--revision`).
    strict: bool,
}

impl Live {
    /// Attach as the agent `name`; `None` when no Varos is open, and nothing was run. Any other
    /// failure (two Varos open, a refusal) is an error, never taken for "not open".
    pub fn attach(mut backend: Box<dyn Backend>, name: &str) -> Result<Option<Self>, String> {
        let list = match list_boards(backend.as_mut(), name) {
            Ok(list) => list,
            Err(e) if e == crate::varos_connect::HOST_NOT_RUNNING => return Ok(None),
            Err(e) => return Err(e),
        };
        let boards = list.get("boards").and_then(Value::as_array).cloned().ok_or("the open Varos did not answer with its boards")?;
        Ok(Some(Self { backend, boards, board: None, revision: None, strict: false }))
    }

    /// Work on the open board `id`. With `revision`, only if it is still at that revision.
    pub fn on_board(&mut self, id: &str, revision: Option<u64>) -> Result<(), String> {
        let entry = self.boards.iter().find(|b| b["board"] == id).ok_or_else(|| {
            error(BOARD_NOT_FOUND, format!("no open board has the id `{id}`; `vectorcraft-cli boards` lists them. Nothing was run."))
        })?;
        let current = entry["revision"].as_u64();
        if revision.is_some() && revision != current {
            let now = current.map_or_else(|| "unknown".to_string(), |r| r.to_string());
            return Err(error(STALE_REVISION, format!("board `{id}` is at revision {now}: it changed since you read it. Nothing was run.")));
        }
        self.board = Some(id.to_string());
        self.revision = current;
        self.strict = revision.is_some();
        Ok(())
    }

    /// Work on the file at `path`: on the board that has it open (`alreadyOpen: true`), else on a
    /// new board opened from it. Refused when several boards have it open.
    pub fn open(&mut self, path: &str) -> Result<Value, String> {
        let path = absolute(path)?;
        let same = |b: &Value| {
            let Some(open) = b["path"].as_str() else { return false };
            open == path || matches!((std::fs::canonicalize(open), std::fs::canonicalize(&path)), (Ok(a), Ok(b)) if a == b)
        };
        let found: Vec<Value> = self.boards.iter().filter(|b| same(b)).cloned().collect();
        match found.as_slice() {
            [] => self.execute("document.open", json!({"path": path})),
            [one] => {
                let id = one["board"].as_str().ok_or("the open Varos listed a board without an id")?.to_string();
                self.on_board(&id, None)?;
                Ok(json!({"alreadyOpen": true, "title": one["title"], "dirty": one["dirty"]}))
            }
            several => {
                let ids: Vec<&str> = several.iter().filter_map(|b| b["board"].as_str()).collect();
                Err(error(BOARD_REQUIRED, format!("{path} is open in several boards ({}): name one with --board. Nothing was run.", ids.join(", "))))
            }
        }
    }

    /// Run one command on the run's board.
    pub fn execute(&mut self, command: &str, params: Value) -> Result<Value, String> {
        if command == "file.open" {
            // The app reads the file in the background and answers before its board exists: the
            // next steps would run on the board before it.
            return Err("file.open does not say which board it opened: use --in FILE or document.open. Nothing was run.".into());
        }
        let opener = OPENERS.contains(&command);
        let board = self.board.clone().filter(|_| !opener);
        if board.is_none() && !opener {
            return Err(error(BOARD_REQUIRED, format!("`{command}` acts on a board, and the run has none. Nothing was run.")));
        }
        let mut step = json!({"id": command, "params": params});
        boards::unqualify_tool(&mut step, board.as_deref(), "command_run")?;
        // After the references are plain ids again: a `path` can be a path object's.
        absolute_params(&mut step["params"])?;
        let line = json!({"command": command, "params": step["params"]});
        let strict = std::mem::take(&mut self.strict);
        let mut r = self.send(&board, self.revision.filter(|_| strict), &line);
        // The app knows which commands write a file, and runs nothing for one that comes without
        // the revision the run last read.
        if let (Err(e), Some(_), Some(revision), false) = (&r, &board, self.revision, strict)
            && boards::code_of(e) == Some(BOARD_REQUIRED)
        {
            r = self.send(&board, Some(revision), &line);
        }
        let mut result = r?;
        let ran = self.backend.last_board();
        if opener {
            let made = match ran["opened"].as_array().map(Vec::as_slice) {
                Some([one]) => one.as_str().map(str::to_string),
                _ => None,
            };
            self.board = Some(made.ok_or_else(|| format!("`{command}` ran, but did not answer with the one board it opened; the run stops"))?);
            self.revision = None;
        }
        if let (Some(board), Some(r)) = (&self.board, ran["revision"].as_u64())
            && ran["board"] == board.as_str()
        {
            self.revision = Some(r);
        }
        if let Some(board) = &self.board {
            boards::qualify(&mut result, board);
        }
        Ok(result)
    }

    /// Where the last step ran, for its line of output: `(board, revision)`.
    pub fn place(&self) -> (Option<&str>, Option<u64>) {
        (self.board.as_deref(), self.revision)
    }

    fn send(&mut self, board: &Option<String>, revision: Option<u64>, line: &Value) -> Result<Value, String> {
        let target = match (board, revision) {
            (Some(board), Some(r)) => json!({"board": board, "revision": r}),
            (Some(board), None) => json!({ "board": board }),
            (None, _) => Value::Null,
        };
        self.backend.set_target(Some(target))?;
        let r = self.backend.call("engine.execute", line.clone());
        self.backend.set_target(None)?;
        r
    }
}

/// `path` against this process's folder: the app has another.
fn absolute(path: &str) -> Result<String, String> {
    let abs = std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?;
    abs.into_os_string().into_string().map_err(|_| format!("{path}: the absolute path is not UTF-8"))
}

/// A step's own `path` and `folder` made absolute, as a headless run reads them.
fn absolute_params(params: &mut Value) -> Result<(), String> {
    for key in ["path", "folder"] {
        if let Some(Value::String(p)) = params.get_mut(key)
            && !p.is_empty()
            && !Path::new(p).is_absolute()
        {
            *p = absolute(p)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    const A: &str = "0123abcd-1";
    const B: &str = "0123abcd-2";
    const NEW: &str = "0123abcd-3";

    type Seen = Arc<Mutex<Vec<(Value, Value)>>>;

    /// A stand-in for Varos with boards A (rev 5) and B (rev 9): it records each line with its
    /// target, moves the revision on edits, and refuses writes without the current revision, as
    /// `crates/ui-egui/src/varos/boards.rs` does.
    struct Fake {
        boards: Value,
        revision: u64,
        target: Value,
        last: Value,
        client: Value,
        seen: Seen,
        /// The person edits the board right after this many lines.
        person_after: Option<usize>,
    }

    impl Backend for Fake {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            self.last = Value::Null;
            if method == boards::LIST {
                assert_eq!(self.client["title"], "Kit");
                return Ok(json!({ "boards": self.boards }));
            }
            assert_eq!(method, "engine.execute");
            self.seen.lock().unwrap().push((params.clone(), self.target.clone()));
            let command = params["command"].as_str().unwrap();
            if OPENERS.contains(&command) {
                self.revision = 1;
                self.last = json!({"board": NEW, "revision": 1, "opened": [NEW]});
                return Ok(json!({"index": 2}));
            }
            let writes = command == "document.save" || command == "document.export";
            match self.target["revision"].as_u64() {
                None if writes => return Err(error(BOARD_REQUIRED, "pass the revision")),
                Some(r) if r != self.revision => return Err(error(STALE_REVISION, "changed")),
                _ => {}
            }
            if !writes {
                self.revision += 1;
            }
            self.last = json!({"board": self.target["board"], "revision": self.revision, "opened": []});
            if self.person_after == Some(self.seen.lock().unwrap().len()) {
                self.revision += 1;
            }
            Ok(json!({"id": 7, "objects": 2}))
        }
        fn has_ui(&self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "fake".into()
        }
        fn set_client(&mut self, c: &Value) {
            self.client = c.clone();
        }
        fn set_target(&mut self, t: Option<Value>) -> Result<(), String> {
            self.target = t.unwrap_or_default();
            Ok(())
        }
        fn last_board(&self) -> Value {
            self.last.clone()
        }
    }

    fn live(person_after: Option<usize>) -> (Live, Seen) {
        let seen = Seen::default();
        let boards = json!([
            {"board": A, "title": "a", "path": "/x/a.varos", "dirty": true, "revision": 5, "front": false},
            {"board": B, "title": "b", "path": null, "dirty": false, "revision": 9, "front": true},
        ]);
        let fake = Fake { boards, revision: 5, target: Value::Null, last: Value::Null, client: Value::Null, seen: seen.clone(), person_after };
        (Live::attach(Box::new(fake), "Kit").unwrap().unwrap(), seen)
    }

    #[test]
    fn steps_name_their_board_and_writes_carry_the_revision_last_read() {
        let (mut l, seen) = live(None);
        l.on_board(A, None).unwrap();
        let r = l.execute("shape.rectangle", json!({"x": 1})).unwrap();
        assert_eq!(r, json!({"id": format!("{A}:7"), "objects": 2}), "ids carry their board, counts stay counts");
        l.execute("paint.setFill", json!({"ids": [r["id"]], "color": "#ff0000"})).unwrap();
        l.execute("text.createInPath", json!({"path": r["id"], "mode": "onPath"})).unwrap();
        assert_eq!(seen.lock().unwrap()[2].0["params"]["path"], 7, "a path object, not a file");
        assert_eq!(l.place(), (Some(A), Some(8)));
        l.execute("document.save", json!({})).unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].1, json!({"board": A}));
        assert_eq!(seen[1].0["params"]["ids"], json!([7]), "references are plain ids on the way in");
        assert_eq!(seen.last().unwrap().1, json!({"board": A, "revision": 8}));
    }

    /// The person changed the board between the run's last step and its save: not written.
    #[test]
    fn a_board_somebody_changed_since_is_not_written() {
        let (mut l, _) = live(Some(1));
        l.on_board(A, None).unwrap();
        l.execute("shape.rectangle", json!({})).unwrap();
        assert!(l.execute("document.save", json!({})).unwrap_err().starts_with(STALE_REVISION));
        // The person's edits don't stop the run's own edits.
        assert!(l.execute("shape.rectangle", json!({})).is_ok());
        // `--revision`: the board must still be where the agent read it.
        let (mut l, seen) = live(None);
        assert!(l.on_board(A, Some(4)).unwrap_err().starts_with(STALE_REVISION));
        l.on_board(A, Some(5)).unwrap();
        l.execute("shape.rectangle", json!({})).unwrap();
        l.execute("shape.rectangle", json!({})).unwrap();
        assert_eq!(seen.lock().unwrap()[0].1, json!({"board": A, "revision": 5}));
        assert_eq!(seen.lock().unwrap()[1].1, json!({"board": A}));
    }

    #[test]
    fn no_board_and_another_boards_objects_are_refused_before_anything_is_sent() {
        let (mut l, seen) = live(None);
        assert!(l.execute("shape.rectangle", json!({})).unwrap_err().starts_with(BOARD_REQUIRED), "never the board in front");
        assert!(l.on_board("0123abcd-8", None).unwrap_err().starts_with(BOARD_NOT_FOUND));
        l.on_board(A, None).unwrap();
        assert!(l.execute("object.setProps", json!({"ids": [format!("{B}:7")]})).unwrap_err().starts_with("wrong_board"));
        assert!(l.execute("file.open", json!({"path": "/x/b.varos"})).unwrap_err().contains("document.open"));
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn a_run_goes_on_in_the_board_its_step_made_and_in_the_file_already_open() {
        let (mut l, seen) = live(None);
        l.execute("file.new", json!({"width": 10})).unwrap();
        assert_eq!(l.place(), (Some(NEW), Some(1)));
        l.execute("document.export", json!({"path": "out.png"})).unwrap();
        let (line, target) = seen.lock().unwrap().last().unwrap().clone();
        assert_eq!(target, json!({"board": NEW, "revision": 1}));
        assert!(Path::new(line["params"]["path"].as_str().unwrap()).is_absolute(), "{line}");
        let (mut l, seen) = live(None);
        assert_eq!(l.open("/x/a.varos").unwrap()["alreadyOpen"], true);
        assert_eq!(l.place(), (Some(A), Some(5)));
        assert!(seen.lock().unwrap().is_empty(), "not opened twice");
        l.open("/x/other.varos").unwrap();
        assert_eq!(l.place().0, Some(NEW));
    }

    #[test]
    fn a_file_open_in_two_boards_is_ambiguous() {
        let (mut l, _) = live(None);
        l.boards[1]["path"] = json!("/x/a.varos");
        assert!(l.open("/x/a.varos").unwrap_err().contains("several boards"));
    }

    #[test]
    fn names_are_made_safe_and_default_to_agent() {
        assert_eq!(agent_name(None), "Agent");
        assert_eq!(agent_name(Some(" \u{202e}Kit\n")), "Kit");
        assert_eq!(agent_name(Some("\u{200b}")), "Agent");
    }
}
