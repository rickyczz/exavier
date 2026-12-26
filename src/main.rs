#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// SPDX-License-Identifier: GPL-3.0-or-later
use anyhow::Result;
use exavier::{host::App, prefs, shell};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

fn main() {
    let smoke = cfg!(debug_assertions) && std::env::args().any(|a| a == "--smoke");
    if let Err(e) = run(smoke) {
        let message = format!("Exavier could not start.\n\n{e:#}");
        if smoke {
            eprintln!("{message}")
        } else {
            shell::report(&message)
        }
        std::process::exit(1);
    }
}
fn run(smoke: bool) -> Result<()> {
    let launch = shell::Launch::parse(&std::env::args().nth(1).unwrap_or_default());
    let Some(_owner) = shell::Instance::acquire(smoke, launch)? else {
        return Ok(());
    };
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let result = (|| {
        let path = if smoke {
            let dir = std::env::current_dir()?
                .join("test-output")
                .join(format!("native-{}", std::process::id()));
            std::fs::create_dir_all(&dir)?;
            dir
        } else {
            prefs::app_dir()?
        };
        let rx = shell::init()?;
        let mut app = App::new(path, smoke)?;
        app.start(launch)?;
        shell::event_loop(|e| app.process(e), rx)?;
        app.finish()
    })();
    unsafe { CoUninitialize() }
    result
}
