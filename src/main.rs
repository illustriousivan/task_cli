mod app;

use clap::Parser;
use std::io;
use task_cli::JsonStorage;

use crate::app::{App, Cli};

fn main() {
    let cli = Cli::parse();

    // Initialize app with storage
    let storage = Box::new(JsonStorage::new("tasks.json"));
    let mut app = App::new(storage, Box::new(io::stdin()), Box::new(io::stdout()));

    // Dispatch command through App
    match app.dispatch(cli.command) {
        Ok(_) => {}
        Err(e) => eprintln!("Error: {:?}", e),
    }
}
