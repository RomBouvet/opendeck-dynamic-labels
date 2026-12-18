mod poll;
mod shell;

use openaction::{async_trait, Action, Instance, OpenActionResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct RunSettings {
	down: String,
	up: String,
	status: String,
	interval: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ToggleSettings {
	command0: String,
	command1: String,
	status: String,
	#[serde(rename = "stateCommand")]
	state_command: String,
	interval: u64,
	state: u16,
}

struct RunAction;

#[async_trait]
impl Action for RunAction {
	const UUID: &'static str = "me.rb.liveaction.run";
	type Settings = RunSettings;

	async fn will_appear(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		poll::sync(instance, &settings.status, "", settings.interval, true);
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		poll::stop(&instance.instance_id);
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		poll::sync(instance, &settings.status, "", settings.interval, false);
		Ok(())
	}

	async fn key_down(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		press(instance, &settings.down).await
	}

	async fn key_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		press(instance, &settings.up).await
	}
}

struct ToggleAction;

#[async_trait]
impl Action for ToggleAction {
	const UUID: &'static str = "me.rb.liveaction.toggle";
	type Settings = ToggleSettings;

	async fn will_appear(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		poll::sync(
			instance,
			&settings.status,
			&settings.state_command,
			settings.interval,
			true,
		);
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _settings: &Self::Settings) -> OpenActionResult<()> {
		poll::stop(&instance.instance_id);
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		poll::sync(
			instance,
			&settings.status,
			&settings.state_command,
			settings.interval,
			false,
		);
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, settings: &Self::Settings) -> OpenActionResult<()> {
		poll::invalidate(&instance.instance_id);
		let same_command = {
			let left = settings.command0.trim();
			let right = settings.command1.trim();
			!left.is_empty() && left == right
		};
		let (command, next) = if same_command {
			(settings.command0.clone(), None)
		} else {
			let current = current_state(instance, settings).await;
			let next = 1 - current;
			let command = if next == 0 { settings.command0.clone() } else { settings.command1.clone() };
			(command, Some(next))
		};
		if command.trim().is_empty() {
			log::warn!("toggle state has no command");
			instance.show_alert().await?;
			return Ok(());
		}
		match shell::run(&command).await {
			Ok(line) => show_command_text(instance, &line).await,
			Err(err) => {
				log::warn!("toggle command failed: {err}");
				instance.show_alert().await?;
				return Ok(());
			}
		}
		if settings.state_command.trim().is_empty() {
			if let Some(next) = next {
				let mut updated = settings.clone();
				updated.state = next;
				instance.set_settings(&updated).await?;
				poll::apply_state(instance, next).await;
			}
		}
		Ok(())
	}
}

async fn current_state(instance: &Instance, settings: &ToggleSettings) -> u16 {
	if settings.state_command.trim().is_empty() {
		return settings.state.min(1);
	}
	match shell::run_text(&settings.state_command).await {
		shell::TextResult::Line(line) => shell::parse_state(&line).unwrap_or_else(|| {
			log::warn!("state command printed {line:?}, expected 0 or 1");
			poll::cached_state(&instance.instance_id).unwrap_or(0)
		}),
		shell::TextResult::Failed(err) => {
			log::warn!("state command failed: {err}");
			poll::cached_state(&instance.instance_id).unwrap_or(0)
		}
		shell::TextResult::Skipped => 0,
	}
}

async fn press(instance: &Instance, command: &str) -> OpenActionResult<()> {
	if command.trim().is_empty() {
		return Ok(());
	}
	poll::invalidate(&instance.instance_id);
	match shell::run(command).await {
		Ok(line) => show_command_text(instance, &line).await,
		Err(err) => {
			log::warn!("command failed: {err}");
			instance.show_alert().await?;
		}
	}
	Ok(())
}

async fn show_command_text(instance: &Instance, line: &str) {
	if !line.is_empty() {
		poll::apply_title(instance, line).await;
	}
}

#[tokio::main]
async fn main() -> OpenActionResult<()> {
	env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
	openaction::register_action(RunAction).await;
	openaction::register_action(ToggleAction).await;
	openaction::run(std::env::args().collect()).await
}
