//! Varos: the Quick start in `--help`, `commands --search/--ids`, and `run --live` against a
//! stand-in of the open app. Every run gets its own agents folder, so none can reach a real Varos.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use varos_agents::endpoint::{self, Endpoint};
use varos_agents::{auth, boards};

const BIN: &str = env!("CARGO_BIN_EXE_vectorcraft-cli");
const BOARD: &str = "0123abcd-1";
const NEW: &str = "0123abcd-2";

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("varos-cli-live-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn cli(cwd: &Path, args: &[&str]) -> Output {
    Command::new(BIN).args(args).current_dir(cwd).env(endpoint::DIR_ENV, cwd.join("agents")).env("VECTORCRAFT_NO_PREFS", "1").output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn lines(o: &Output) -> Vec<Value> {
    assert!(o.status.success(), "{}{}", text(&o.stderr), text(&o.stdout));
    text(&o.stdout).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

/// The error of a run that printed nothing else.
fn refused(o: &Output) -> String {
    assert!(!o.status.success() && o.stdout.is_empty(), "{}", text(&o.stdout));
    text(&o.stderr)
}

/// A stand-in for the open Varos: published as the app publishes itself, it proves its key, wants
/// the token, and answers as `crates/ui-egui/src/varos/boards.rs` does. Returns the requests.
fn stand_in(cwd: &Path) -> Arc<Mutex<Vec<Value>>> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let e = Endpoint::new(listener.local_addr().unwrap().port()).unwrap();
    endpoint::publish(&cwd.join("agents"), &e).unwrap();
    std::fs::write(cwd.join("open.varos"), "").unwrap();
    let seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    let file = cwd.join("open.varos").to_string_lossy().into_owned();
    std::thread::spawn(move || {
        let mut revision = 3;
        for stream in listener.incoming().map_while(Result::ok) {
            let mut out = stream.try_clone().unwrap();
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if let Some(proof) = auth::answer_hello(line.trim().as_bytes(), &e.server_key) {
                    writeln!(out, "{proof}").unwrap();
                    continue;
                }
                assert!(auth::has_token(line.as_bytes(), &e.token));
                let v: Value = serde_json::from_str(&line).unwrap();
                let command = v["params"]["command"].as_str().unwrap_or_default();
                let mut reply = if v["method"] == boards::LIST {
                    json!({"ok": true, "result": {"boards": [{"board": BOARD, "title": "open", "path": file, "dirty": true, "front": true, "revision": revision}]}})
                } else if command == "file.new" {
                    json!({"ok": true, "result": {"index": 1}, "varos": {"board": NEW, "revision": 1, "opened": [NEW]}})
                } else if command == "document.export" && v["target"]["revision"].is_null() {
                    json!({"ok": false, "error": boards::error(boards::BOARD_REQUIRED, "pass the revision")})
                } else {
                    revision += 1;
                    json!({"ok": true, "result": {"id": 7}, "varos": {"board": v["target"]["board"], "revision": revision, "opened": []}})
                };
                reply["id"] = v["id"].clone();
                log.lock().unwrap().push(v);
                writeln!(out, "{reply}").unwrap();
            }
        }
    });
    seen
}

/// The Quick start is taken from the printed help and run as it stands there.
#[test]
fn the_quick_start_in_the_help_runs_as_printed() {
    let d = folder("quick");
    let help = text(&cli(&d, &["--help"]).stdout);
    let (_, rest) = help.split_once("cat > steps.json <<'EOF'\n").unwrap();
    let (steps, rest) = rest.split_once("\nEOF\n").unwrap();
    let command = rest.lines().next().unwrap();
    std::fs::write(d.join("steps.json"), steps).unwrap();
    let args: Vec<&str> = command.split_whitespace().collect();
    assert_eq!(args[0], "vectorcraft-cli");
    let out = lines(&cli(&d, &args[1..]));
    assert_eq!(out.len(), 9, "7 steps and 2 exports");
    let png = std::fs::read(d.join("out.png")).unwrap();
    assert_eq!(&png[16..24], [0, 0, 3, 32, 0, 0, 2, 88], "800 × 600");
    let svg = std::fs::read_to_string(d.join("out.svg")).unwrap().to_lowercase();
    // The fills landed on the object just made, which has the default black stroke.
    assert!(svg.contains("#3366ff") && svg.contains("#ffcc00") && svg.contains("hello") && svg.contains("stroke=\"#000000\""), "{svg}");
    let info = text(&cli(&d, &["info", "hello.varos"]).stdout);
    assert!(info.contains("\"Type\": 1"), "{info}");
    // The stroke hint works as written.
    let r = lines(&cli(
        &d,
        &["run", "--in", "hello.varos", "--cmd", "select.all", "--cmd", "paint.setStroke", "--params", "{\"none\": true}", "--export", "bare.svg"],
    ));
    assert_eq!(r.len(), 4);
    assert!(!std::fs::read_to_string(d.join("bare.svg")).unwrap().contains("stroke=\"#000000\""));
}

#[test]
fn every_format_the_help_calls_writable_is_written() {
    let d = folder("formats");
    let help = text(&cli(&d, &["--help"]).stdout);
    let list = help.lines().find_map(|l| l.trim().strip_prefix("Writable formats: ")).unwrap();
    let exts: Vec<&str> = list.split([' ', ',']).filter_map(|w| w.strip_prefix('.')).collect();
    assert!(exts.contains(&"varos") && exts.contains(&"vectorcraft") && exts.contains(&"jpeg"), "{list}");
    for e in exts {
        vectorcraft_engine::cmd::fileio::writable_format(None, Some(&format!("x.{e}"))).unwrap();
    }
    lines(&cli(&d, &["run", "--cmd", "file.new", "--cmd", "document.save", "--params", "{\"path\": \"a.vectorcraft\"}"]));
    assert!(d.join("a.vectorcraft").exists());
}

#[test]
fn commands_can_be_searched_and_listed_by_id() {
    let d = folder("commands");
    let json_of = |args: &[&str]| -> Vec<Value> { serde_json::from_slice(&cli(&d, args).stdout).unwrap() };
    let all = json_of(&["commands"]);
    let found = json_of(&["commands", "--search", "SETFILL"]);
    assert!(found.iter().any(|c| c["id"] == "paint.setFill") && found.len() < all.len());
    assert!(json_of(&["commands", "--search", "create text"]).iter().any(|c| c["id"] == "text.create"), "labels match too");
    let ids = text(&cli(&d, &["commands", "--ids"]).stdout);
    assert_eq!(ids.lines().count(), all.len());
    assert!(ids.lines().any(|l| l == "text.create — Create Text"));
    let both = text(&cli(&d, &["commands", "--ids", "--search", "text.create"]).stdout);
    assert!(both.lines().count() < 10 && both.contains("text.create — Create Text"), "{both}");
    assert!(cli(&d, &["commands", "--search", "no such thing", "--ids"]).stdout.is_empty());
    assert!(refused(&cli(&d, &["commands", "--search"])).contains("needs a text"));
    assert!(refused(&cli(&d, &["commands", "--nope"])).contains("unknown commands option"));
}

#[test]
fn a_live_run_works_in_the_open_app_under_its_name() {
    let d = folder("live");
    let seen = stand_in(&d);
    let r = lines(&cli(
        &d,
        &[
            "run",
            "--live",
            "--as",
            "Kit",
            "--board",
            BOARD,
            "--cmd",
            "shape.rectangle",
            "--cmd",
            "object.delete",
            "--params",
            "{\"ids\": [\"$0.id\"]}",
            "--export",
            "o.png",
        ],
    ));
    assert_eq!(r[0], json!({"step": "live", "live": true, "agent": "Kit", "board": BOARD, "revision": 3}));
    assert_eq!((&r[1]["result"]["id"], &r[1]["board"], &r[1]["revision"]), (&json!(format!("{BOARD}:7")), &json!(BOARD), &json!(4)));
    assert_eq!(r.len(), 4);
    let seen = seen.lock().unwrap();
    assert!(seen.iter().all(|v| v["actor"]["label"] == "Kit"), "{seen:?}");
    let steps: Vec<&Value> = seen.iter().filter(|v| v["method"] == "engine.execute").collect();
    assert_eq!(steps[1]["params"]["params"]["ids"], json!([7]));
    let export = steps.last().unwrap();
    assert_eq!(export["target"], json!({"board": BOARD, "revision": 5}));
    assert!(export["params"]["params"]["path"].as_str().is_some_and(|p| Path::new(p).is_absolute() && p.ends_with("o.png")));
    assert!(!d.join("o.png").exists(), "the app writes the file, not the CLI");
}

#[test]
fn a_live_run_finds_the_open_file_or_makes_its_own_board() {
    let d = folder("targets");
    let seen = stand_in(&d);
    let r = lines(&cli(&d, &["run", "--live", "--in", "open.varos", "--cmd", "shape.rectangle"]));
    assert_eq!((&r[0]["agent"], &r[1]["result"]["alreadyOpen"], &r[1]["board"]), (&json!("Agent"), &json!(true), &json!(BOARD)));
    let r = lines(&cli(&d, &["run", "--live", "--cmd", "file.new", "--cmd", "shape.rectangle"]));
    assert_eq!(r[2]["board"], NEW);
    assert_eq!(seen.lock().unwrap().last().unwrap()["target"]["board"], NEW);
    let list: Value = serde_json::from_slice(&cli(&d, &["boards"]).stdout).unwrap();
    assert_eq!(list["boards"][0]["board"], BOARD);
}

#[test]
fn with_no_varos_open_a_live_run_is_headless_and_says_so() {
    let d = folder("fallback");
    let r = lines(&cli(&d, &["run", "--live", "--cmd", "file.new", "--cmd", "select.all", "--export", "o.svg"]));
    assert_eq!((&r[0]["live"], &r[0]["reason"]), (&json!(false), &json!("host_not_running")));
    assert!(r[1].get("board").is_none() && d.join("o.svg").exists());
    assert!(refused(&cli(&d, &["run", "--live", "--board", BOARD, "--cmd", "shape.rectangle"])).contains("host_not_running"));
    assert!(refused(&cli(&d, &["boards"])).contains("host_not_running"));
}

/// Refused with the same words whether or not a Varos is open, before anything reaches it.
#[test]
fn a_run_that_does_not_say_its_board_is_refused() {
    for open in [false, true] {
        let d = folder(if open { "refused-open" } else { "refused" });
        let seen = open.then(|| stand_in(&d));
        for (args, why) in [
            (&["--live", "--cmd", "shape.rectangle"][..], "vectorcraft-cli boards"),
            (&["--live", "--export", "o.png"], "vectorcraft-cli boards"),
            (&["--live", "--board", BOARD, "--in", "open.varos"], "not both"),
            (&["--live", "--board", BOARD, "--cmd", "file.new"], "leave one out"),
            (&["--live", "--revision", "3", "--cmd", "file.new"], "goes with the --board"),
            (&["--as", "Kit", "--cmd", "file.new"], "need --live"),
            (&["--board", BOARD, "--cmd", "shape.rectangle"], "need --live"),
        ] {
            let err = refused(&cli(&d, &[&["run"], args].concat()));
            assert!(err.contains(why), "{args:?}: {err}");
        }
        assert!(seen.is_none_or(|s| s.lock().unwrap().is_empty()));
    }
}
