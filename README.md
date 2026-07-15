# Task CLI

A lightweight, robust command-line interface (CLI) tool built with Rust for
efficient task management. This project provides a clean way to organize your
daily activities, track progress, and persist your data using a local JSON
storage system.

## 🚀 Features

- **Create Tasks**: Add new tasks with custom descriptions, or run `task_cli create` without flags for an interactive prompt.
- **List Tasks**: View tasks filtered by status, or show all tasks with `--all`.
Default shows only Todo and InProgress tasks.
- **Update Tasks**: Modify existing tasks by description, status, or both
simultaneously. Both options can be combined to update multiple fields at once.
- **Remove Tasks**: Delete individual tasks by their unique identifier when they
are no longer needed.
- **Clear All Tasks**: Remove all tasks at once with confirmation prompt, or
mark them as done.
- **Status Tracking**: Categorize tasks into `Todo`, `InProgress`, or `Done`.
- **JSON Persistence**: Automatically saves your tasks to a local JSON file.

## 🛠 Tech Stack

- **Language**: [Rust](https://www.rust-lang.org/)
- **CLI Framework**: [Clap](https://clap.rs/)
- **Serialization**: [Serde](https://serde.rs/)
- **Storage**: Local JSON File System

## 📋 Installation

Prerequisites: [Rust and Cargo](https://rustup.rs/)

Install globally via cargo:

  ```bash
  cargo install task_cli --git https://github.com/illustriousivan/task_cli.git
  ```

Uninstall:

  ```bash
  cargo uninstall task_cli
  ```

## 📖 Usage Examples

- **Create a task**:

  ```bash
  task_cli create --description "Finish the portfolio project"
  ```

- **Create a task interactively**:

  ```bash
  task_cli create
  # Prompts: Description: ... Create task 'X'? (Y/n):
  ```

- **List all tasks**:

  ```bash
  task_cli list --all
  ```

- **List tasks by status** (case-insensitive, supports spaces and hyphens):

  ```bash
  task_cli list --status todo
  task_cli list --status "in-progress"
  task_cli list --status done
  ```

- **Update a task** (change description):

  ```bash
  task_cli update <id> --description "New description"
  ```

- **Update a task status**:

  ```bash
  task_cli update <id> --status done
  ```

- **Update both description and status at once**:

  ```bash
  task_cli update <id> --description "Completed task" --status done
  ```

- **Remove a task**:

  ```bash
  task_cli remove <id>
  ```

- **Clear all tasks** (with confirmation):

  ```bash

  task_cli clear
  # Prompts: This will remove them permanently all tasks. Are you sure? (y/N):
 
  ```

- **Clear all tasks without prompting**:

  ```bash
  task_cli clear --yes
  ```

- **Mark all tasks as done instead of removing**:

  ```bash

  task_cli clear --done
  # Prompts: This will mark as done all tasks. Are you sure? (y/N):
 
  ```

## 🏗 Architecture

- `src/core/`: Contains the core domain models (`tasks.rs`) and status parsing (`status.rs`).
- `src/app/commands.rs`: Command definitions for CLI operations (Create, List,
Update, Remove, Clear).
- `src/storage/`: Handles data persistence, specifically `json_storage.rs`
for file I/O.
- `src/app.rs`: The main application logic and command dispatcher.

## 🤝 Contributing

Contributions are welcome! Please refer to the `CONTRIBUTING.md` for guidelines.

## 🗺 Roadmap

See [`ROADMAP.md`](./ROADMAP.md) for the full development plan.

---

*This project is a showcase of Rust proficiency, focusing on clean architecture,
trait-based polymorphism, and robust error handling.*
