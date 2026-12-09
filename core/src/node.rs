// Demo parsing scripts (scripts/*.cjs) on Node + @laihoe/demoparser2.
// The installed app ships a parser folder next to the exe (own node.exe and scripts); without it
// we're running from source and use the system node and the repo's scripts/.
use std::path::{Path, PathBuf};
use std::process::Command;

fn parser_dir() -> Option<PathBuf> {
    let d = std::env::current_exe().ok()?.parent()?.join("parser");
    d.join("scripts").is_dir().then_some(d)
}

fn command(script: &str) -> (Command, PathBuf) {
    if let Some(dir) = parser_dir() {
        let node = dir.join("node.exe");
        let cmd = if node.exists() { Command::new(node) } else { Command::new("node") };
        return (cmd, dir.join("scripts").join(script));
    }
    (Command::new("node"), Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("scripts").join(script))
}

pub fn run(script: &str, args: &[&str]) -> Result<String, String> {
    let (mut cmd, script) = command(script);
    cmd.arg(script).args(args);
    crate::util::no_window(&mut cmd);
    let out = cmd.output().map_err(|e| t!("Couldn't start node: {e}", e))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

/// node.exe for our own scripts (the bodycam install calls model merging outside scripts/)
pub fn exe() -> Command {
    if let Some(node) = parser_dir().map(|d| d.join("node.exe")).filter(|n| n.exists()) {
        return Command::new(node);
    }
    Command::new("node")
}
