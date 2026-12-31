//! Starting with the computer: a systemd unit of the user, a LaunchAgent, or the Run key of the Windows user. Nobody needs to be an administrator.

use crate::{NAME, Options, PORT, answers, data_folder};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const UNIT: &str = "lectusplay-home.service";
const LABEL: &str = "app.lectusplay.home";
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Runs one of the system's own programs, and gives what it said.
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    let said = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if o.status.success() { Ok(said(&o.stdout)) } else { Err(format!("{program} {}: {}", args.join(" "), said(&o.stderr))) }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| ".".into(), PathBuf::from)
}

/// Where the program lives once it is installed: what was downloaded may be thrown away.
fn place() -> PathBuf {
    if cfg!(windows) {
        data_folder().join("lectusplay-home.exe")
    } else if cfg!(target_os = "macos") {
        data_folder().join("lectusplay-home")
    } else {
        home().join(".local/bin/lectusplay-home")
    }
}
fn unit() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map_or_else(|| home().join(".config"), PathBuf::from).join("systemd/user").join(UNIT)
}
fn agent() -> PathBuf {
    home().join("Library/LaunchAgents").join(format!("{LABEL}.plist"))
}

/// What the program is started with: only what is not the usual.
fn words(o: &Options) -> Vec<String> {
    let mut l = vec![];
    let whole = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.into()).display().to_string();
    if o.data != data_folder() {
        l.extend(["--data".into(), whole(&o.data)]);
    }
    if o.port != PORT {
        l.extend(["--port".into(), o.port.to_string()]);
    }
    if o.name != NAME {
        l.extend(["--name".into(), o.name.clone()]);
    }
    for f in &o.films {
        l.extend(["--films".into(), whole(f)]);
    }
    l
}

/// One word of ExecStart: systemd has signs of its own for %, $ and \.
fn systemd_word(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))
}
fn systemd(program: &Path, words: &[String]) -> String {
    let line: Vec<String> = std::iter::once(program.display().to_string()).chain(words.iter().cloned()).map(|w| systemd_word(&w)).collect();
    format!(
        "[Unit]\nDescription={NAME}\nAfter=network.target\n\n[Service]\nExecStart={}\nRestart=on-failure\nRestartSec=5\nNoNewPrivileges=yes\n\n[Install]\nWantedBy=default.target\n",
        line.join(" ")
    )
}
fn plist(program: &Path, words: &[String]) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let line: String = std::iter::once(program.display().to_string()).chain(words.iter().cloned()).map(|w| format!("<string>{}</string>", safe(&w))).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{LABEL}</string>\n<key>ProgramArguments</key><array>{line}</array>\n<key>RunAtLoad</key><true/>\n<key>KeepAlive</key><true/>\n<key>ProcessType</key><string>Background</string>\n</dict></plist>\n"
    )
}
/// A command line of Windows: a \ counts double only before a ".
fn windows_word(s: &str) -> String {
    let (mut o, mut back) = (String::from("\""), 0);
    for c in s.chars() {
        match c {
            '\\' => back += 1,
            '"' => o.push_str(&"\\".repeat(back * 2 + 1)),
            _ => o.push_str(&"\\".repeat(back)),
        }
        if c != '\\' {
            back = 0;
            o.push(c);
        }
    }
    o + &"\\".repeat(back * 2) + "\""
}

fn write(to: &Path, text: &str) -> Result<(), String> {
    let e = |e: std::io::Error| format!("{} cannot be written: {e}", to.display());
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).map_err(e)?;
    std::fs::write(to, text).map_err(e)
}

/// Copies this program to its place. A newer one takes the place of the one before.
fn settle() -> Result<PathBuf, String> {
    let (from, to) = (std::env::current_exe().map_err(|e| e.to_string())?, place());
    if from.canonicalize().ok() == to.canonicalize().ok() && to.exists() {
        return Ok(to);
    }
    let e = |e: std::io::Error| format!("{} cannot be written: {e}", to.display());
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).map_err(e)?;
    // Beside it first: a program that runs cannot be written over, but its name can be taken.
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    std::fs::write(&new, std::fs::read(&from).map_err(e)?).map_err(e)?;
    #[cfg(unix)]
    std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(e)?;
    let _ = std::fs::remove_file(&old);
    if to.exists() {
        std::fs::rename(&to, &old).map_err(e)?;
    }
    std::fs::rename(&new, &to).map_err(e)?;
    let _ = std::fs::remove_file(&old);
    Ok(to)
}

/// The numbers of the user, for launchctl.
fn gui() -> Result<String, String> {
    Ok(format!("gui/{}", run("id", &["-u"])?))
}
/// Ends the installed one on Windows, but not this one.
fn end_others() {
    let _ = run("taskkill", &["/F", "/IM", "lectusplay-home.exe", "/FI", &format!("PID ne {}", std::process::id())]);
}

pub fn install(o: &Options) -> Result<String, String> {
    if cfg!(target_os = "linux") && run("systemctl", &["--user", "show-environment"]).is_err() {
        return Err("This computer has no systemd for users, so it cannot start by itself this way. Let your system run lectusplay-home at the start, or use Docker.".into());
    }
    // One that somebody started by hand, or in Docker, would be in the way.
    if answers(o.port) && !installed() {
        return Err(format!("LectusPlay Home runs on port {} already. End that one first.", o.port));
    }
    if cfg!(windows) {
        end_others();
    }
    let (program, words) = (settle()?, words(o));
    let mut more = "";
    if cfg!(windows) {
        let line = std::iter::once(program.display().to_string()).chain(["behind".into()]).chain(words.iter().cloned()).map(|w| windows_word(&w)).collect::<Vec<_>>().join(" ");
        run("reg", &["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &line, "/f"])?;
        behind(o)?;
    } else if cfg!(target_os = "macos") {
        let gui = gui()?;
        write(&agent(), &plist(&program, &words))?;
        let _ = run("launchctl", &["bootout", &format!("{gui}/{LABEL}")]);
        // It takes a moment until the one before is gone.
        let end = Instant::now() + Duration::from_secs(10);
        while let Err(e) = run("launchctl", &["bootstrap", &gui, &agent().display().to_string()]) {
            if Instant::now() > end {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    } else {
        write(&unit(), &systemd(&program, &words))?;
        run("systemctl", &["--user", "daemon-reload"])?;
        run("systemctl", &["--user", "enable", UNIT])?;
        run("systemctl", &["--user", "restart", UNIT])?;
        // Without this it only runs while somebody is logged in.
        if run("loginctl", &["enable-linger"]).is_err() {
            more = "\nIt runs while you are logged in. For always: sudo loginctl enable-linger $USER";
        }
    }
    let end = Instant::now() + Duration::from_secs(10);
    while !answers(o.port) {
        if Instant::now() > end {
            return Err(format!("It is installed, but does not answer on port {}. Run {} to see why.", o.port, program.display()));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let at = crate::web::own_address(None, o.port).map(|a| format!("\nOpen http://{a} on any device to get LectusPlay.")).unwrap_or_default();
    Ok(format!("LectusPlay Home is running, and starts with the computer.{at}{more}"))
}

pub fn remove() -> Result<String, String> {
    if !installed() {
        return Ok("It is not installed.".into());
    }
    if cfg!(windows) {
        run("reg", &["delete", KEY, "/v", NAME, "/f"])?;
        end_others();
    } else if cfg!(target_os = "macos") {
        let _ = run("launchctl", &["bootout", &format!("{}/{LABEL}", gui()?)]);
        std::fs::remove_file(agent()).map_err(|e| e.to_string())?;
    } else {
        run("systemctl", &["--user", "disable", "--now", UNIT])?;
        std::fs::remove_file(unit()).map_err(|e| e.to_string())?;
        let _ = run("systemctl", &["--user", "daemon-reload"]);
    }
    // On Windows a program cannot take itself away.
    let _ = std::fs::remove_file(place());
    Ok("LectusPlay Home has ended, and no longer starts with the computer. Its data is still there.".into())
}

pub fn installed() -> bool {
    if cfg!(windows) {
        run("reg", &["query", KEY, "/v", NAME]).is_ok()
    } else if cfg!(target_os = "macos") {
        agent().exists()
    } else {
        unit().exists()
    }
}

/// Starts the program without a window, and does not wait for it.
pub fn behind(o: &Options) -> Result<String, String> {
    let program = if cfg!(windows) { place() } else { std::env::current_exe().map_err(|e| e.to_string())? };
    let mut c = Command::new(program);
    c.args(words(o)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    c.spawn().map(|_| String::new()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_for_the_system() {
        let o = Options { data: "/srv/my data".into(), port: 9, name: "Anna's 100% <Home>".into(), films: vec!["/films/$x".into(), "/more".into()] };
        let w = words(&o);
        assert_eq!(w.len(), 10);
        let u = systemd(Path::new("/home/anna b/x"), &w);
        assert!(u.contains("ExecStart=\"/home/anna b/x\" \"--data\" \"/srv/my data\" \"--port\" \"9\" \"--name\" \"Anna's 100%% <Home>\" \"--films\" \"/films/$$x\" \"--films\" \"/more\"\n"), "{u}");
        let p = plist(Path::new("/A & B/x"), &w);
        assert!(p.contains("<array><string>/A &amp; B/x</string><string>--data</string>") && p.contains("100% &lt;Home&gt;"), "{p}");
        assert_eq!([r"C:\a b\", r#"say "x\""#, "x"].map(windows_word), [r#""C:\a b\\""#, r#""say \"x\\\"""#, r#""x""#]);
        assert!(words(&Options { data: data_folder(), port: PORT, name: NAME.into(), films: vec![] }).is_empty());
    }
}
