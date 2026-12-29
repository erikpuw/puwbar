#![windows_subsystem = "windows"]

mod desktop;
mod gfx;
mod glass;
mod lang;
mod liquid;
mod settings;
mod shell;
mod tap;
mod text;
mod tray;
mod ui;
mod widget;
mod widget_popup;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, pid] = args.as_slice() {
        match mode.as_str() {
            "--guard-session" => return tap::detach_watcher(pid),
            "--watch" => return tap::watch(pid.parse().unwrap_or(0)),
            _ => {}
        }
    }
    let result = if args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--standalone" | "--preview" | "--guard" | "--diagnose"
        )
    }) {
        ui::run()
    } else {
        let seconds = args
            .windows(2)
            .find(|a| a[0] == "--test-seconds")
            .map(|a| a[1].parse::<u32>())
            .transpose()
            .map_err(|_| "--test-seconds needs a whole number.".to_string());
        seconds.and_then(tap::run)
    };
    if let Err(error) = result {
        desktop::show_error(&error);
        std::process::exit(1);
    }
}
