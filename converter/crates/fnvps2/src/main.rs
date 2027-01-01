fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // A panic must never show the player the language's own words or a backtrace. What it said is kept, and told in one line at the end.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(fnvps2::keep_words));
    if args.is_empty() && fnvps2::system::double_clicked() {
        fnvps2::system::no_console();
        if fnvps2::window::run().is_ok() { return }
    }
    fnvps2::system::some_console();
    let result = fnvps2::run(&args);
    std::panic::set_hook(hook);
    if let Err(e) = &result {
        eprintln!("\nSorry, this did not work.\n{e}");
    }
    // After a double click the window would close before anyone has read it.
    if args.is_empty() || fnvps2::system::own_window() {
        println!("\nPress Enter to close.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    if result.is_err() {
        std::process::exit(1);
    }
}
