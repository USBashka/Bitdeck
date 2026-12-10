#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
fn main() {
    #[cfg(target_os = "windows")]
    {
        let app = std::env::args_os()
            .nth(1)
            .map_or_else(rusterize_app::App::default, |path| {
                rusterize_app::App::from_path(std::path::Path::new(&path))
            });
        if let Err(error) = rusterize::run_app(app) {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!("Для запуска Bitdeck требуется Windows.");
        std::process::exit(1);
    }
}
