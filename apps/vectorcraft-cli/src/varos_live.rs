//! Varos: `run --live` and `boards`, the CLI side of `vectorcraft_mcp::varos_live`: the options,
//! which combinations of them say what board the run works on, and the fall-back to a headless run
//! when no Varos is open.

use serde_json::{Value, json};
use vectorcraft_mcp::VarosAttach;
use vectorcraft_mcp::varos_live::{Live, OPENERS, agent_name, list_boards};

/// The options of `run` that are about the open Varos.
#[derive(Default)]
pub struct Options {
    pub live: bool,
    pub name: Option<String>,
    pub board: Option<String>,
    pub revision: Option<u64>,
}

/// What a `run` works in, and the first line it prints (none without `--live`).
pub type Started = (Option<Live>, Option<Value>);

/// Check the options and attach. `input` is `--in`, `first` the first step's command. The checks
/// come before the open Varos is looked for, so a command line is right or wrong whether or not
/// one is open.
pub fn start(o: &Options, input: Option<&str>, first: Option<&str>) -> Result<Started, String> {
    if !o.live {
        if o.name.is_some() || o.board.is_some() || o.revision.is_some() {
            return Err("--as, --board and --revision need --live".into());
        }
        return Ok((None, None));
    }
    let opens = first.is_some_and(|c| OPENERS.contains(&c));
    match (&o.board, input) {
        (Some(_), Some(_)) => return Err("give --board (a board already open) or --in (a file), not both".into()),
        (Some(_), None) if opens => {
            return Err(format!("--board names an open board, but the first step ({}) makes another: leave one out", first.unwrap_or_default()));
        }
        (None, _) if o.revision.is_some() => return Err("--revision goes with the --board it is of".into()),
        (None, None) if !opens => {
            return Err("--live needs to know its board: give --board ID (`vectorcraft-cli boards` lists the open ones) or --in FILE, or start with file.new. The board in front of the person is never assumed. Nothing was run.".into());
        }
        _ => {}
    }
    let name = agent_name(o.name.as_deref());
    let Some(mut live) = Live::attach(Box::new(VarosAttach::new()), &name)? else {
        if let Some(board) = &o.board {
            return Err(format!(
                "host_not_running: Varos is not open, so there is no board `{board}`. Use --in FILE to work on a file either way. Nothing was run."
            ));
        }
        let note = "Varos is not open: running headless. Only what the steps save or export is kept.";
        return Ok((None, Some(json!({"step": "live", "live": false, "reason": "host_not_running", "note": note}))));
    };
    if let Some(board) = &o.board {
        live.on_board(board, o.revision)?;
    }
    let line = placed(json!({"step": "live", "live": true, "agent": name}), Some(&live));
    Ok((Some(live), Some(line)))
}

/// `line` with the board it ran on and that board's revision, in a live run.
pub fn placed(mut line: Value, live: Option<&Live>) -> Value {
    if let Some((Some(board), revision)) = live.map(Live::place) {
        line["board"] = json!(board);
        line["revision"] = json!(revision);
    }
    line
}

/// `vectorcraft-cli boards`: the boards open in Varos.
pub fn boards() -> Result<Value, String> {
    list_boards(&mut VarosAttach::new(), &agent_name(None))
}
