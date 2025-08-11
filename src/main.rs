use core::task;
use std::{
    collections::HashMap,
    fs::{self},
    process::{Command, ExitCode},
};

use serde_json::Value;

struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    const fn new(major: u32, minor: u32, patch: u32) -> Self {
        return Version {
            major,
            minor,
            patch,
        };
    }
}

const VERSION: Version = Version::new(0, 1, 0);

struct Task {
    pub id: u32,
    pub name: String,
    pub command: String,
}

struct Arg {
    pub arg_str: String,
    pub description: String,
    pub is_set: bool,
}

impl Arg {
    fn new(arg: DTaskKeyword, desc: &str) -> Self {
        Arg {
            arg_str: arg.as_str().to_string(),
            description: desc.to_string(),
            is_set: false,
        }
    }
}

fn parse_tasks(tasks: &[Value]) -> HashMap<String, Task> {
    let mut task_map: HashMap<String, Task> = HashMap::new();
    for (id, task_json) in (0_u32..).zip(tasks.iter()) {
        let mut new_task = Task {
            id,
            name: String::new(),
            command: String::new(),
        };

        let name = &task_json["name"];
        if !name.is_null() {
            if let Some(name_str) = name.as_str() {
                new_task.name = name_str.to_string();
            }
        }
        let command = &task_json["command"];
        if !command.is_null() {
            if let Some(command_str) = command.as_str() {
                new_task.command = command_str.to_string();
            }
        }
        task_map.insert(new_task.name.clone(), new_task);
    }
    task_map
}

struct TaskError {
    task_id: u32,
    task_command: String,
    error_messages: Vec<String>,
}

enum DTaskKeyword {
    Eval,
    Help,
    Version,
}

impl DTaskKeyword {
    fn as_str(&self) -> &'static str {
        match self {
            DTaskKeyword::Eval => "eval",
            DTaskKeyword::Help => "help",
            DTaskKeyword::Version => "version",
        }
    }

    fn iter() -> impl Iterator<Item = DTaskKeyword> {
        [DTaskKeyword::Eval, DTaskKeyword::Help].into_iter()
    }

    fn is_keyword(word: &String) -> bool {
        for keyword in DTaskKeyword::iter() {
            if keyword.as_str() == word {
                return true;
            }
        }
        false
    }
}

fn evaluate_tasks(task_map: &HashMap<String, Task>) -> Vec<TaskError> {
    let mut task_errors: Vec<TaskError> = vec![];
    for task in task_map.values() {
        let mut task_error = TaskError {
            task_id: task.id,
            task_command: task.command.clone(),
            error_messages: vec![],
        };
        if task.name.is_empty() {
            task_error
                .error_messages
                .push("no \"name\" define".to_owned());
        }
        if task.command.is_empty() {
            task_error
                .error_messages
                .push("no \"command\" define".to_owned());
        }
        if DTaskKeyword::is_keyword(&task.name) {
            let message = format!("use of protected keyword '{}'", task.name).to_string();
            task_error.error_messages.push(message);
        }
        if !task_error.error_messages.is_empty() {
            task_errors.push(task_error);
        }
    }
    task_errors
}

fn print_task_config_errors(errors: Vec<TaskError>) {
    for error in errors {
        println!("Invalid Configuration for Task {}:", error.task_id);
        for error_message in error.error_messages {
            println!("  {}", error_message);
        }
    }
}

macro_rules! dtask_eprintln {
    ($($arg:tt)*) => {
        eprint!("dtask: ");
        eprintln!($($arg)*);
    };
}

fn remove_invalid_task_configs(tasks: &mut HashMap<String, Task>, errors: &Vec<TaskError>) {
    for error in errors {
        tasks.remove(&error.task_command);
    }
}

fn main() -> ExitCode {
    let mut help_arg = Arg::new(DTaskKeyword::Help, "Show help dialog");
    let mut version_arg = Arg::new(DTaskKeyword::Version, "Show dtask version");
    let mut eval_arg = Arg::new(DTaskKeyword::Eval, "Evaluation dev task configuration");

    let mut args = std::env::args();
    for arg in &mut args {
        if help_arg.arg_str == arg {
            help_arg.is_set = true;
        } else if eval_arg.arg_str == arg {
            eval_arg.is_set = true;
        } else if version_arg.arg_str == arg {
            version_arg.is_set = true;
        }
    }

    let dtask_args = [&help_arg, &version_arg, &eval_arg];

    let file_path = ".devtask.json";
    let content = fs::read_to_string(file_path);
    if content.is_err() {
        dtask_eprintln!("Error reading JSON file: {}", file_path);
        return ExitCode::FAILURE;
    }

    let json_obj_result = serde_json::from_str::<Value>(&content.unwrap());
    if json_obj_result.is_err() {
        dtask_eprintln!("Error parsing JSON: {}", file_path);
        return ExitCode::FAILURE;
    }

    let json_obj = json_obj_result.unwrap();

    let mut task_map: HashMap<String, Task> = parse_tasks(json_obj["tasks"].as_array().unwrap());

    let errors = evaluate_tasks(&task_map);

    if eval_arg.is_set {
        print_task_config_errors(errors);
        return ExitCode::SUCCESS;
    }

    remove_invalid_task_configs(&mut task_map, &errors);

    if version_arg.is_set {
        println!(
            "dtask (v{}.{}.{})",
            VERSION.major, VERSION.minor, VERSION.patch
        );
        return ExitCode::SUCCESS;
    }

    if help_arg.is_set {
        println!(
            "dtask (v{}.{}.{})",
            VERSION.major, VERSION.minor, VERSION.patch
        );
        for arg in dtask_args {
            println!("{:>10} : {}", arg.arg_str, arg.description);
        }
        println!("────────────────────────────────────");
        for task in task_map.values() {
            println!("{} : {:>10}", task.id, task.name);
        }
        return ExitCode::SUCCESS;
    }

    let mut return_code = ExitCode::SUCCESS;

    for arg in args {
        if !task_map.contains_key(&arg) {
            continue;
        }

        let task = &task_map[&arg];

        let mut command = task.command.clone();
        if command.contains("'") {
            command = task.command.replace("'", "\"");
        }
        let child = Command::new("sh").arg("-c").arg(command).spawn();

        if child.is_err() {
            dtask_eprintln!("Error starting child process: {}", task.command);
            return ExitCode::FAILURE;
        }

        let status = child.unwrap().wait().expect("failed to wait on child");
        if status.code().is_none() || status.code().unwrap() != 0 {
            return_code = ExitCode::FAILURE;
        }

        println!(
            "task '{}' exit with status {}",
            task.name,
            status.code().unwrap()
        );
    }

    return_code
}
