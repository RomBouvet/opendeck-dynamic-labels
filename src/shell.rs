use std::process::Stdio;
use std::time::Duration;

use tokio::sync::Mutex;

/// One shell at a time, so two keys do not run device commands concurrently.
static LOCK: Mutex<()> = Mutex::const_new(());

const TIMEOUT: Duration = Duration::from_secs(8);
const TITLE_CHARS: usize = 48;

pub enum TextResult {
	Skipped,
	Line(String),
	Failed(String),
}

pub fn first_line(text: &str) -> String {
	text.lines()
		.find(|line| !line.trim().is_empty())
		.unwrap_or("")
		.trim()
		.chars()
		.take(TITLE_CHARS)
		.collect()
}

/// `0` / `off` / `false` / `no`, or `1` / `on` / `true` / `yes`.
pub fn parse_state(text: &str) -> Option<u16> {
	match text.trim().to_ascii_lowercase().as_str() {
		"0" | "off" | "false" | "no" => Some(0),
		"1" | "on" | "true" | "yes" => Some(1),
		_ => None,
	}
}

/// Runs a command. On success, returns the first line of stdout, or an empty string when it printed nothing.
pub async fn run(command: &str) -> Result<String, String> {
	let output = exec(command).await?;
	if output.status.success() {
		Ok(first_line(&String::from_utf8_lossy(&output.stdout)))
	} else {
		Err(failure_detail(&output))
	}
}

pub async fn run_text(command: &str) -> TextResult {
	let command = command.trim();
	if command.is_empty() {
		return TextResult::Skipped;
	}
	match exec(command).await {
		Ok(output) if output.status.success() => {
			let line = first_line(&String::from_utf8_lossy(&output.stdout));
			if line.is_empty() {
				TextResult::Failed("empty output".to_owned())
			} else {
				TextResult::Line(line)
			}
		}
		Ok(output) => TextResult::Failed(failure_detail(&output)),
		Err(err) => TextResult::Failed(err),
	}
}

async fn exec(command: &str) -> Result<std::process::Output, String> {
	let command = command.trim();
	if command.is_empty() {
		return Err("empty command".to_owned());
	}
	let _guard = LOCK.lock().await;
	let child = tokio::process::Command::new("sh")
		.arg("-c")
		.arg(command)
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.kill_on_drop(true)
		.output();
	match tokio::time::timeout(TIMEOUT, child).await {
		Ok(Ok(output)) => Ok(output),
		Ok(Err(err)) => Err(err.to_string()),
		Err(_) => Err("timed out".to_owned()),
	}
}

fn failure_detail(output: &std::process::Output) -> String {
	let stderr = first_line(&String::from_utf8_lossy(&output.stderr));
	let stdout = first_line(&String::from_utf8_lossy(&output.stdout));
	let detail = if stderr.is_empty() { stdout } else { stderr };
	match output.status.code() {
		Some(code) => format!("exit {code}: {detail}"),
		None => format!("signal: {detail}"),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn first_line_skips_blank_lines_and_truncates() {
		assert_eq!(first_line("\n  1000\nrest\n"), "1000");
		assert_eq!(first_line(&"x".repeat(80)).chars().count(), TITLE_CHARS);
	}

	#[test]
	fn parse_state_accepts_words() {
		assert_eq!(parse_state(" ON "), Some(1));
		assert_eq!(parse_state("false"), Some(0));
		assert_eq!(parse_state("dpi = 1000"), None);
	}
}
