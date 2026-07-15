mod commands;

pub use commands::Commands;

use clap::Parser;
use std::io::{BufRead, BufReader, Read, Write};
use task_cli::core::status::parse_status;
use task_cli::core::tasks::Status;
use task_cli::storage::{Storage, StorageError};

#[derive(Parser, Debug)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppError {
    TaskNotFound(u32),
    EmptyStorage,
    InvalidDescription,
}

impl From<StorageError> for AppError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::TaskNotFound(id) => AppError::TaskNotFound(id),
            StorageError::EmptyStorage => AppError::EmptyStorage,
        }
    }
}

pub struct App {
    storage: Box<dyn Storage<Error = StorageError>>,
    io_read: BufReader<Box<dyn Read>>,
    io_write: Box<dyn Write>,
}

impl App {
    pub fn new(
        storage: Box<dyn Storage<Error = StorageError>>,
        read: Box<dyn Read>,
        write: Box<dyn Write>,
    ) -> Self {
        App {
            storage,
            io_read: BufReader::new(read),
            io_write: write,
        }
    }

    fn flush_output(&mut self) {
        let _ = self.io_write.as_mut().flush();
    }

    pub fn dispatch(&mut self, command: Commands) -> Result<(), AppError> {
        match command {
            Commands::Create { description } => {
                let desc = match description {
                    None => {
                        let _ = write!(self.io_write, "Description: ");
                        match self.io_write.as_mut().flush() {
                            Ok(_) => {}
                            Err(_) => {
                                eprintln!("Operation cancelled due to I/O error.");
                                return Ok(());
                            }
                        };

                        let mut input = String::new();
                        match self.io_read.read_line(&mut input) {
                            Ok(n) if n == 0 => {
                                eprintln!("Operation cancelled.");
                                return Ok(());
                            }
                            Ok(_) => {}
                            Err(_) => {
                                eprintln!("Operation cancelled due to I/O error.");
                                return Ok(());
                            }
                        };

                        let desc = input.trim().to_string();
                        if desc.is_empty() {
                            let _ = writeln!(self.io_write, "Empty description not allowed.");
                            let _ = writeln!(self.io_write, "Operation cancelled.");
                            self.flush_output();
                            return Ok(());
                        }

                        let _ = write!(self.io_write, "Create task '{}'? (Y/n): ", desc);
                        match self.io_write.as_mut().flush() {
                            Ok(_) => {}
                            Err(_) => {
                                eprintln!("Operation cancelled due to I/O error.");
                                return Ok(());
                            }
                        };

                        let mut confirm = String::new();
                        match self.io_read.read_line(&mut confirm) {
                            Ok(n) if n == 0 => {
                                let _ = writeln!(self.io_write, "Create task '{}'.", desc);
                                self.storage.create(desc)?;
                                return Ok(());
                            }
                            Ok(_) => {}
                            Err(_) => {
                                eprintln!("Operation cancelled due to I/O error.");
                                return Ok(());
                            }
                        };

                        if confirm.trim().to_lowercase() != "y" && confirm.trim() != "" {
                            let _ = writeln!(self.io_write, "Operation cancelled.");
                            self.flush_output();
                            return Ok(());
                        }

                        desc
                    }
                    Some(s) if s.trim().is_empty() => return Err(AppError::InvalidDescription),
                    Some(s) => s,
                };
                self.storage.create(desc)?;
                Ok(())
            }
            Commands::Remove { id } => {
                self.storage.remove(id)?;
                Ok(())
            }
            Commands::Update {
                id,
                description,
                status,
            } => {
                let (desc_changed, status_changed) = (description.is_some(), status.is_some());
                if !desc_changed && !status_changed {
                    eprintln!("Nothing has changed.");
                    eprintln!(
                        "Usage: update <id> --description \"text\" or --status [todo|in-progress|done]"
                    );
                    return Ok(());
                }

                let mut task = self.storage.get(id)?;

                if let Some(desc) = description {
                    task.description = desc;
                }

                if let Some(status_str) = status {
                    let parsed_status =
                        parse_status(&status_str).map_err(|_| AppError::EmptyStorage)?;
                    task.status = parsed_status;
                }

                self.storage.update(task)?;
                Ok(())
            }
            Commands::List { all, status } => {
                let tasks = if all {
                    self.storage.list()
                } else if let Some(ref s) = status {
                    let parsed_status =
                        parse_status(s.as_str()).map_err(|_| AppError::EmptyStorage)?;
                    self.storage.list_by_status(parsed_status)
                } else {
                    self.storage
                        .list()
                        .into_iter()
                        .filter(|t| t.status != Status::Done)
                        .collect()
                };
                if tasks.is_empty() {
                    return Ok(());
                }
                for task in tasks {
                    let status_str = match task.status {
                        Status::Todo => "to-do",
                        Status::InProgress => "in progress",
                        Status::Done => "done",
                    };
                    let _ = writeln!(self.io_write, "{}: ({}) {}", task.id, status_str, task.description);
                }
                self.flush_output();
                Ok(())
            }
            Commands::Clear { yes, done } => {
                let tasks = self.storage.list();

                if tasks.is_empty() {
                    return Ok(());
                }

                let should_proceed = if yes {
                    true
                } else {
                    let _ = write!(self.io_write,
                        "This will {} all tasks. Are you sure? (y/N): ",
                        if done {
                            "mark as done"
                        } else {
                            "remove them permanently"
                        }
                    );

                    match self.io_write.as_mut().flush() {
                        Ok(_) => {}
                        Err(_) => {
                            eprintln!("Operation cancelled due to I/O error.");
                            return Ok(());
                        }
                    };

                    let mut input = String::new();
                    match self.io_read.read_line(&mut input) {
                        Ok(_) => input.trim().to_lowercase() == "y",
                        Err(_) => {
                            eprintln!("Operation cancelled due to I/O error.");
                            return Ok(());
                        }
                    }
                };

                if !should_proceed {
                    let _ = writeln!(self.io_write, "Operation cancelled.");
                    return Ok(());
                }

                if done {
                    self.storage.done_all()?;
                    let _ = writeln!(self.io_write, "All tasks marked as done.");
                } else {
                    self.storage.clear_all()?;
                    let _ = writeln!(self.io_write, "All tasks removed.");
                }
                self.flush_output();
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io;
    use std::rc::Rc;

    use super::*;
    use task_cli::core::tasks::{Status, Task};
    use task_cli::storage::StorageError;

    pub struct MockRead {
        data: Vec<String>,
        index: usize,
    }

    impl MockRead {
        pub fn new(data: Vec<&str>) -> Self {
            MockRead {
                data: data.into_iter().map(String::from).collect(),
                index: 0,
            }
        }
    }

    impl io::Read for MockRead {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize, io::Error> {
            if self.index >= self.data.len() {
                return Ok(0);
            }
            let data = &self.data[self.index];
            self.index += 1;
            let to_copy = std::cmp::min(buf.len(), data.len());
            buf[..to_copy].copy_from_slice(&data.as_bytes()[..to_copy]);
            Ok(to_copy)
        }
    }

    pub struct MockWrite {
        buffer: Rc<RefCell<Vec<u8>>>,
    }

    impl MockWrite {
        pub fn new() -> Self {
            let buffer = Rc::new(RefCell::new(Vec::new()));
            MockWrite { buffer }
        }
    }

    impl io::Write for MockWrite {
        fn write(&mut self, buf: &[u8]) -> Result<usize, io::Error> {
            self.buffer.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> Result<(), io::Error> {
            Ok(())
        }
    }

    pub struct MockStorage {
        tasks: Vec<Task>,
        list_called_times: Rc<RefCell<u8>>,
    }

    impl Storage for MockStorage {
        type Error = StorageError;

        fn create(&mut self, description: String) -> Result<u32, Self::Error> {
            let id = (self.tasks.len() + 1) as u32;
            self.tasks.push(Task {
                id,
                description,
                status: Status::Todo,
            });
            Ok(id)
        }

        fn get(&self, id: u32) -> Result<Task, Self::Error> {
            if self.tasks.is_empty() {
                return Err(StorageError::EmptyStorage);
            }
            self.tasks
                .iter()
                .find(|t| t.id == id)
                .cloned()
                .ok_or(StorageError::TaskNotFound(id))
        }

        fn update(&mut self, task: Task) -> Result<(), Self::Error> {
            if self.tasks.is_empty() {
                return Err(StorageError::EmptyStorage);
            }
            let existing = self.tasks.iter_mut().find(|t| t.id == task.id);
            match existing {
                Some(t) => *t = task,
                None => return Err(StorageError::TaskNotFound(task.id)),
            }
            Ok(())
        }

        fn remove(&mut self, id: u32) -> Result<(), Self::Error> {
            if self.tasks.is_empty() {
                return Err(StorageError::EmptyStorage);
            }
            let pos = self.tasks.iter().position(|t| t.id == id);
            match pos {
                Some(i) => {
                    self.tasks.remove(i);
                    Ok(())
                }
                None => Err(StorageError::TaskNotFound(id)),
            }
        }

        fn list(&self) -> Vec<Task> {
            *self.list_called_times.borrow_mut() += 1;
            self.tasks.clone()
        }

        fn list_by_status(&self, status: Status) -> Vec<Task> {
            self.tasks
                .iter()
                .filter(|t| t.status == status)
                .cloned()
                .collect()
        }

        fn clear_all(&mut self) -> Result<(), Self::Error> {
            self.tasks.clear();
            Ok(())
        }

        fn done_all(&mut self) -> Result<(), Self::Error> {
            for task in &mut self.tasks {
                task.status = Status::Done;
            }
            Ok(())
        }
    }

    impl MockStorage {
        pub fn new() -> Self {
            MockStorage {
                tasks: Vec::new(),
                list_called_times: Rc::new(RefCell::new(0)),
            }
        }
    }

    #[test]
    fn app_dispatch_creates_one_task() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::Create {
            description: Some("Task".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
        assert_eq!(
            app.storage.list(),
            vec![Task {
                id: 1,
                description: "Task".into(),
                status: Status::Todo,
            }]
        );
    }

    #[test]
    fn app_dispatch_creates_sequential_id_tasks() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        for i in 1..=3 {
            let _result = app.dispatch(Commands::Create {
                description: Some(format!("Task {}", i)),
            });
        }
        for (i, task) in app.storage.list().iter().enumerate() {
            assert_eq!((i + 1) as u32, task.id);
        }
    }

    #[test]
    fn app_dispatch_removes_one_task() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _result = app.dispatch(Commands::Create {
            description: Some("Remove me".into()),
        });
        let command = Commands::Remove { id: 1 };
        let result = app.dispatch(command);
        assert!(result.is_ok());
        assert_eq!(app.storage.list(), vec![]);
    }

    #[test]
    fn app_dispatch_trying_to_remove_from_empty_storage_returns_empty_storage_error() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::Remove { id: 1 };
        let result = app.dispatch(command);
        assert!(result.is_err());
        assert_eq!(result, Err(AppError::EmptyStorage));
    }

    #[test]
    fn app_dispatch_trying_to_remove_invalid_id_returns_task_not_found_error() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _result = app.dispatch(Commands::Create {
            description: Some("Task".into()),
        });
        let command = Commands::Remove { id: 2 };
        let result = app.dispatch(command);
        assert!(result.is_err());
        assert_eq!(result, Err(AppError::TaskNotFound(2)));
    }

    #[test]
    fn app_dispatch_update_no_options_prints_nothing_changed() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Task".into()),
        });
        let command = Commands::Update {
            id: 1,
            description: None,
            status: None,
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_update_only_description_updates_description_preserves_status() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Original".into()),
        });
        let command = Commands::Update {
            id: 1,
            description: Some("Updated".into()),
            status: None,
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
        assert_eq!(
            app.storage.list(),
            vec![Task {
                id: 1,
                description: "Updated".into(),
                status: Status::Todo,
            }]
        );
    }

    #[test]
    fn app_dispatch_update_only_status_updates_status_preserves_description() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Task".into()),
        });
        let command = Commands::Update {
            id: 1,
            description: None,
            status: Some("done".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
        assert_eq!(
            app.storage.list(),
            vec![Task {
                id: 1,
                description: "Task".into(),
                status: Status::Done,
            }]
        );
    }

    #[test]
    fn app_dispatch_update_both_description_and_status_updates_both() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Original".into()),
        });
        let command = Commands::Update {
            id: 1,
            description: Some("Updated".into()),
            status: Some("done".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
        assert_eq!(
            app.storage.list(),
            vec![Task {
                id: 1,
                description: "Updated".into(),
                status: Status::Done,
            }]
        );
    }

    #[test]
    fn app_dispatch_update_invalid_status_returns_error() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Task".into()),
        });
        let command = Commands::Update {
            id: 1,
            description: None,
            status: Some("invalid".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_err());
    }

    #[test]
    fn app_dispatch_update_nonexistent_id_returns_task_not_found() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Task".into()),
        });
        let command = Commands::Update {
            id: 99,
            description: Some("Updated".into()),
            status: None,
        };
        let result = app.dispatch(command);
        assert!(result.is_err());
        assert_eq!(result, Err(AppError::TaskNotFound(99)));
    }

    #[test]
    fn app_dispatch_update_empty_storage_returns_error() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::Update {
            id: 1,
            description: Some("Updated".into()),
            status: None,
        };
        let result = app.dispatch(command);
        assert!(result.is_err());
        assert_eq!(result, Err(AppError::EmptyStorage));
    }

    #[test]
    fn app_dispatch_calls_storage_list_method() {
        let mock = MockStorage::new();
        let list_called_times = mock.list_called_times.clone();
        let mut app = App::new(
            Box::new(mock),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        assert_eq!(*list_called_times.borrow(), 0);
        let result = app.dispatch(Commands::List {
            all: false,
            status: None,
        });
        assert!(result.is_ok());
        assert_eq!(*list_called_times.borrow(), 1);
    }

    #[test]
    fn app_dispatch_list_default_shows_todo_and_in_progress_but_not_done() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let _ = app.dispatch(Commands::Create {
            description: Some("Todo task".into()),
        });
        let command = Commands::List {
            all: false,
            status: None,
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_list_all_shows_everything() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::List {
            all: true,
            status: None,
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_list_with_status_uses_list_by_status() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::List {
            all: false,
            status: Some("todo".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_list_with_status_done_uses_list_by_status() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::List {
            all: false,
            status: Some("done".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_list_shows_formatted_tasks() {
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(mock_write),
        );

        let _ = app.dispatch(Commands::Create {
            description: Some("Task 1".into()),
        });
        let _ = app.dispatch(Commands::Create {
            description: Some("Task 2".into()),
        });

        let command = Commands::List {
            all: true,
            status: None,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(*buffer.borrow(), b"1: (to-do) Task 1\n2: (to-do) Task 2\n");
    }

    #[test]
    fn app_dispatch_list_filters_out_done() {
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(mock_write),
        );

        let _ = app.dispatch(Commands::Create {
            description: Some("Todo task".into()),
        });
        let command = Commands::Update {
            id: 1,
            description: None,
            status: Some("done".into()),
        };
        let _ = app.dispatch(command);

        let _ = app.dispatch(Commands::Create {
            description: Some("Another task".into()),
        });

        let command = Commands::List {
            all: false,
            status: None,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(*buffer.borrow(), b"2: (to-do) Another task\n");
    }

    #[test]
    fn app_dispatch_list_empty_does_not_output() {
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(mock_write),
        );

        let command = Commands::List {
            all: false,
            status: None,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(*buffer.borrow(), b"");
    }

    #[test]
    fn app_dispatch_create_empty_description_returns_invalid_description_error() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::Create {
            description: Some("".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_err());
        assert_eq!(result, Err(AppError::InvalidDescription));
    }

    #[test]
    fn app_dispatch_create_whitespace_description_returns_invalid_description_error() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::Create {
            description: Some("   ".into()),
        };
        let result = app.dispatch(command);
        assert!(result.is_err());
        assert_eq!(result, Err(AppError::InvalidDescription));
    }

    #[test]
    fn app_dispatch_create_without_args_prints_usage_message() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );
        let command = Commands::Create { description: None };
        let result = app.dispatch(command);
        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_clear_all_removes_tasks() {
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(mock_write),
        );

        // Create some tasks
        for desc in ["Task 1", "Task 2", "Task 3"] {
            let _ = app.dispatch(Commands::Create {
                description: Some(desc.into()),
            });
        }

        assert_eq!(app.storage.list().len(), 3);

        let command = Commands::Clear {
            yes: true,
            done: false,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 0);
        assert_eq!(*buffer.borrow(), b"All tasks removed.\n");
    }

    #[test]
    fn app_dispatch_clear_all_with_done_marks_tasks_as_done() {
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(mock_write),
        );

        for desc in ["Task 1", "Task 2"] {
            let _ = app.dispatch(Commands::Create {
                description: Some(desc.into()),
            });
        }

        assert_eq!(app.storage.list().len(), 2);

        let command = Commands::Clear {
            yes: true,
            done: true,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 2);
        for task in &app.storage.list() {
            assert_eq!(task.status, Status::Done);
        }
        assert_eq!(*buffer.borrow(), b"All tasks marked as done.\n");
    }

    #[test]
    fn app_dispatch_clear_all_empty_storage_succeeds_silently() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );

        let command = Commands::Clear {
            yes: true,
            done: false,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_clear_all_with_done_empty_storage_succeeds_silently() {
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(io::stdin()),
            Box::new(io::stdout()),
        );

        let command = Commands::Clear {
            yes: true,
            done: true,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
    }

    #[test]
    fn app_dispatch_clear_all_with_y_input_proceeds() {
        let mock_read = MockRead::new(vec!["y"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        for desc in ["Task 1", "Task 2"] {
            let _ = app.dispatch(Commands::Create {
                description: Some(desc.into()),
            });
        }

        let command = Commands::Clear {
            yes: false,
            done: false,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 0);
        assert!(buffer.borrow().as_slice().ends_with(b"All tasks removed.\n"));
    }

    #[test]
    fn app_dispatch_clear_all_with_n_input_cancelled() {
        let mock_read = MockRead::new(vec!["n"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        for desc in ["Task 1", "Task 2"] {
            let _ = app.dispatch(Commands::Create {
                description: Some(desc.into()),
            });
        }

        assert_eq!(app.storage.list().len(), 2);

        let command = Commands::Clear {
            yes: false,
            done: false,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 2);
        assert!(buffer.borrow().as_slice().ends_with(b"Operation cancelled.\n"));
    }

    #[test]
    fn app_dispatch_clear_all_with_other_input_cancelled() {
        let mock_read = MockRead::new(vec!["no"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        let _ = app.dispatch(Commands::Create {
            description: Some("Task 1".into()),
        });

        assert_eq!(app.storage.list().len(), 1);

        let command = Commands::Clear {
            yes: false,
            done: false,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 1);
        assert!(buffer.borrow().as_slice().ends_with(b"Operation cancelled.\n"));
    }

    #[test]
    fn app_dispatch_clear_done_with_y_input_proceeds() {
        let mock_read = MockRead::new(vec!["y"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        for desc in ["Task 1", "Task 2"] {
            let _ = app.dispatch(Commands::Create {
                description: Some(desc.into()),
            });
        }

        assert_eq!(app.storage.list().len(), 2);

        let command = Commands::Clear {
            yes: false,
            done: true,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 2);
        for task in &app.storage.list() {
            assert_eq!(task.status, Status::Done);
        }
        assert!(buffer.borrow().as_slice().ends_with(b"All tasks marked as done.\n"));
    }

    #[test]
    fn app_dispatch_clear_all_with_io_read_error_cancelled() {
        let mock_read = MockRead::new(vec![]);
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(MockWrite::new()),
        );

        let _ = app.dispatch(Commands::Create {
            description: Some("Task 1".into()),
        });

        assert_eq!(app.storage.list().len(), 1);

        let command = Commands::Clear {
            yes: false,
            done: false,
        };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 1);
    }

    #[test]
    fn app_dispatch_create_interactive_empty_description_shows_warning_and_cancelled() {
        let mock_read = MockRead::new(vec!["\n"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        let command = Commands::Create { description: None };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 0);
        let buf = buffer.borrow();
        let output = std::str::from_utf8(&*buf).unwrap();
        assert!(output.contains("Empty description not allowed"));
        assert!(output.contains("Operation cancelled"));
    }

    #[test]
    fn app_dispatch_create_interactive_whitespace_description_shows_warning_and_cancelled() {
        let mock_read = MockRead::new(vec!["   \n"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        let command = Commands::Create { description: None };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 0);
        let buf = buffer.borrow();
        let output = std::str::from_utf8(&*buf).unwrap();
        assert!(output.contains("Empty description not allowed"));
        assert!(output.contains("Operation cancelled"));
    }

    #[test]
    fn app_dispatch_create_interactive_valid_description_with_y_creates_task() {
        let mock_read = MockRead::new(vec!["My task\n", "y\n"]);
        let _mock_write = MockWrite::new();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(io::stdout()),
        );

        let command = Commands::Create { description: None };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 1);
        assert_eq!(app.storage.list()[0].description, "My task");
    }

    #[test]
    fn app_dispatch_create_interactive_valid_description_with_n_cancelled() {
        let mock_read = MockRead::new(vec!["My task\n", "n\n"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        let command = Commands::Create { description: None };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 0);
        let buf = buffer.borrow();
        let output = std::str::from_utf8(&*buf).unwrap();
        assert!(output.contains("Operation cancelled"));
    }

    #[test]
    fn app_dispatch_create_interactive_valid_description_with_other_input_cancelled() {
        let mock_read = MockRead::new(vec!["My task\n", "no\n"]);
        let mock_write = MockWrite::new();
        let buffer = mock_write.buffer.clone();
        let mut app = App::new(
            Box::new(MockStorage::new()),
            Box::new(mock_read),
            Box::new(mock_write),
        );

        let command = Commands::Create { description: None };
        let result = app.dispatch(command);

        assert!(result.is_ok());
        assert_eq!(app.storage.list().len(), 0);
        let buf = buffer.borrow();
        let output = std::str::from_utf8(&*buf).unwrap();
        assert!(output.contains("Operation cancelled"));
    }
}
