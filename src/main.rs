use std::{
    array,
    collections::HashMap,
    fs::{self},
    process::{Command, ExitCode},
};

use serde_json::Value;

struct Task {
    pub id: u32,
    pub name: String,
    pub command: String,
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
    Evaluate,
    Help,
}

impl DTaskKeyword {
    fn as_str(&self) -> &'static str {
        match self {
            DTaskKeyword::Eval => "eval",
            DTaskKeyword::Evaluate => "evaluate",
            DTaskKeyword::Help => "help",
        }
    }

    fn iter() -> impl Iterator<Item = DTaskKeyword> {
        [
            DTaskKeyword::Eval,
            DTaskKeyword::Evaluate,
            DTaskKeyword::Help,
        ]
        .into_iter()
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
        if task.command.is_empty() {
            task_error
                .error_messages
                .push("no \"command\" define".to_owned());
        }
        if task.command.is_empty() {
            task_error
                .error_messages
                .push("no \"command\" define".to_owned());
        }
        if DTaskKeyword::is_keyword(&task.command) {
            let message = format!("use of protected keyword '{}'", task.command).to_string();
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
    let mut evaluate = false;
    // let mut dtask_action = false;

    let args = std::env::args();
    // if args.len() >= 2 {
    //     args.for_each(|arg| {
    //         if arg == DTaskKeyword::Eval.as_str() || arg == DTaskKeyword::Evaluate.as_str() {
    //             evaluate = true;
    //             dtask_action = true;
    //         }
    //     });
    // }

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

    remove_invalid_task_configs(&mut task_map, &errors);

    if evaluate && !errors.is_empty() {
        print_task_config_errors(errors);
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
        let child = Command::new("sh")
            .arg("-c")
            .arg(command)
            .spawn();

        if child.is_err() {
            dtask_eprintln!("Error starting child process: {}", task.command);
            return ExitCode::FAILURE;
        }

        let status = child.unwrap().wait().expect("failed to wait on child");
        if status.code().is_none() || status.code().unwrap() != 0 {
            return_code = ExitCode::FAILURE;
        }

        println!("task '{}' exit with status {}", task.name, status.code().unwrap());
    }

    return_code
}
