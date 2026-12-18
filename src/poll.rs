use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use openaction::{get_instance, Instance};
use tokio::task::AbortHandle;

use crate::shell::{self, TextResult};

struct Watch {
	signature: String,
	status: String,
	state_command: String,
	abort: AbortHandle,
}

static WATCHES: LazyLock<Mutex<HashMap<String, Watch>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static TITLES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static STATES: LazyLock<Mutex<HashMap<String, u16>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
	mutex.lock().unwrap_or_else(|err| err.into_inner())
}

pub fn interval_secs(value: u64) -> u64 {
	value.clamp(1, 3600)
}

/// Start or replace the refresh loop for one key. A settings edit waits briefly
/// so a half-typed command is not executed on every keystroke.
pub fn sync(instance: &Instance, status: &str, state_command: &str, interval: u64, immediate: bool) {
	let id = instance.instance_id.clone();
	let interval = interval_secs(interval);
	let signature = format!("{status}\n{state_command}\n{interval}");
	let mut watches = lock(&WATCHES);
	if watches.get(&id).is_some_and(|watch| watch.signature == signature) {
		return;
	}
	if let Some(old) = watches.remove(&id) {
		old.abort.abort();
	}
	if status.trim().is_empty() && state_command.trim().is_empty() {
		return;
	}

	let status_owned = status.to_owned();
	let state_owned = state_command.to_owned();
	let status_task = status_owned.clone();
	let state_task = state_owned.clone();
	let task_id = id.clone();
	let handle = tokio::spawn(async move {
		if !immediate {
			tokio::time::sleep(Duration::from_millis(400)).await;
		}
		loop {
			if !refresh(&task_id, &status_task, &state_task).await {
				break;
			}
			tokio::time::sleep(Duration::from_secs(interval)).await;
		}
	});
	watches.insert(
		id,
		Watch {
			signature,
			status: status_owned,
			state_command: state_owned,
			abort: handle.abort_handle(),
		},
	);
}

pub fn stop(id: &str) {
	if let Some(watch) = lock(&WATCHES).remove(id) {
		watch.abort.abort();
	}
	lock(&TITLES).remove(id);
	lock(&STATES).remove(id);
}

pub fn cached_state(id: &str) -> Option<u16> {
	lock(&STATES).get(id).copied()
}

pub async fn refresh_now(id: &str) {
	let (status, state_command) = {
		let watches = lock(&WATCHES);
		let Some(watch) = watches.get(id) else {
			return;
		};
		(watch.status.clone(), watch.state_command.clone())
	};
	refresh(id, &status, &state_command).await;
}

async fn refresh(id: &str, status: &str, state_command: &str) -> bool {
	let Some(instance) = get_instance(id.to_owned()).await else {
		return false;
	};
	match shell::run_text(status).await {
		TextResult::Skipped => {}
		TextResult::Line(line) => apply_title(&instance, &line).await,
		TextResult::Failed(err) => {
			log::warn!("title command failed: {err}");
			apply_title(&instance, "!").await;
		}
	}
	match shell::run_text(state_command).await {
		TextResult::Skipped => {}
		TextResult::Line(line) => match shell::parse_state(&line) {
			Some(state) => apply_state(&instance, state).await,
			None => log::warn!("state command printed {line:?}, expected 0 or 1"),
		},
		TextResult::Failed(err) => log::warn!("state command failed: {err}"),
	}
	true
}

pub async fn apply_title(instance: &Instance, text: &str) {
	let id = &instance.instance_id;
	if lock(&TITLES).get(id).is_some_and(|current| current == text) {
		return;
	}
	if let Err(err) = instance.set_title(Some(text.to_owned()), None::<u16>).await {
		log::warn!("set_title: {err}");
		return;
	}
	lock(&TITLES).insert(id.clone(), text.to_owned());
}

pub async fn apply_state(instance: &Instance, state: u16) {
	let state = state.min(1);
	let id = &instance.instance_id;
	if lock(&STATES).get(id).is_some_and(|current| *current == state) {
		return;
	}
	if let Err(err) = instance.set_state(state).await {
		log::warn!("set_state: {err}");
		return;
	}
	lock(&STATES).insert(id.clone(), state);
}
