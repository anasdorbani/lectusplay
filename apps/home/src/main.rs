//! The program: runs until it is ended, or `install`, `remove` and `status`.
use lectusplay_home::{NAME, Options, PORT, answers, data_folder, service, start};
use std::io::Write;
use std::path::PathBuf;

const HELP: &str = "LectusPlay Home keeps the LectusPlay apps of one home together.

  lectusplay-home            runs it until you press Ctrl+C
  lectusplay-home install    starts it now, and with the computer
  lectusplay-home remove     ends that; its data stays
  lectusplay-home status     says whether it runs

Choices, also for install:
  --data FOLDER    where it keeps its data   (HOME_DATA)
  --port NUMBER    18333 is where devices look for it   (HOME_PORT)
  --name NAME      what devices call it   (HOME_NAME)
  --films FOLDER   films for all devices   (HOME_FILMS)";

fn main() {
    let (mut what, mut port, mut data, mut name, mut films) = (String::new(), None, None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let to = match a.as_str() {
            "--port" => &mut port,
            "--data" => &mut data,
            "--name" => &mut name,
            "--films" => &mut films,
            "help" | "--help" | "-h" => return println!("{HELP}"),
            "--version" => return println!("{}", env!("CARGO_PKG_VERSION")),
            _ if what.is_empty() && !a.starts_with('-') => {
                what = a;
                continue;
            }
            _ => fail(&format!("{a} is not known.\n\n{HELP}")),
        };
        *to = Some(args.next().unwrap_or_else(|| fail(&format!("{a} needs something after it."))));
    }
    let of = |given: Option<String>, k: &str| given.or_else(|| std::env::var(k).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let port = of(port, "HOME_PORT").map_or(PORT, |p| p.parse().unwrap_or_else(|_| fail("The port is not a number up to 65535.")));
    let o = Options {
        data: of(data, "HOME_DATA").map_or_else(data_folder, PathBuf::from),
        port,
        name: of(name, "HOME_NAME").unwrap_or_else(|| NAME.into()),
        films: of(films, "HOME_FILMS").map(PathBuf::from),
    };
    match what.as_str() {
        "" => {
            let (name, data) = (o.name.clone(), o.data.clone());
            let r = start(o).unwrap_or_else(|e| fail(&e.to_string()));
            // Port 0 takes any free one, and this says which. Nobody has to read it.
            let at = r.address().map(|a| format!("\nOpen http://{a} on any device to get LectusPlay.")).unwrap_or_default();
            let _ = writeln!(std::io::stdout(), "{name} is running on port {}, {} devices. Its data is in {}.{at}", r.port(), r.devices(), data.display());
            r.wait();
        }
        // For the container.
        "check" => std::process::exit(!answers(port) as i32),
        "install" => said(service::install(&o)),
        "remove" => said(service::remove()),
        "status" => {
            let (on, runs) = (service::installed(), answers(port));
            println!("{}", if runs { format!("LectusPlay Home is running on port {port}.") } else { "LectusPlay Home is not running.".into() });
            println!("{}", if on { "It starts with the computer." } else { "It does not start with the computer: lectusplay-home install" });
            std::process::exit(if runs { 0 } else { 3 });
        }
        // How Windows starts it at the login, without a window.
        "behind" => said(service::behind(&o)),
        _ => fail(&format!("{what} is not known.\n\n{HELP}")),
    }
}

fn said(r: Result<String, String>) {
    match r {
        Ok(s) if s.is_empty() => {}
        Ok(s) => println!("{s}"),
        Err(e) => fail(&e),
    }
}
fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(1)
}
