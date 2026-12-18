use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use openaction::{get_instance, Instance};
use tokio::task::AbortHandle;

use crate::shell::{self, TextResult};

struct Watch {
	signature: String,
	abort: AbortHandle,
}

static WATCHES: LazyLock<Mutex<HashMap<String, Watch>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static TITLES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static STATES: LazyLock<Mutex<HashMap<String, u16>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static GENERATION: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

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

	let status_task = status.to_owned();
	let state_task = state_command.to_owned();
	let task_id = id.clone();
	let handle = tokio::spawn(async move {
		if !immediate {
			tokio::time::sleep(Duration::from_millis(400)).await;
		}
		loop {
			let generation = generation(&task_id);
			if !refresh(&task_id, &status_task, &state_task, generation).await {
				break;
			}
			tokio::time::sleep(Duration::from_secs(interval)).await;
		}
	});
	watches.insert(
		id,
		Watch {
			signature,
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
	lock(&GENERATION).remove(id);
}

/// Drop a refresh that started before this press, so it cannot write the old title afterwards.
pub fn invalidate(id: &str) {
	let mut generations = lock(&GENERATION);
	let next = generations.get(id).copied().unwrap_or(0) + 1;
	generations.insert(id.to_owned(), next);
}

fn generation(id: &str) -> u64 {
	lock(&GENERATION).get(id).copied().unwrap_or(0)
}

pub fn cached_state(id: &str) -> Option<u16> {
	lock(&STATES).get(id).copied()
}

async fn refresh(id: &str, status: &str, state_command: &str, generation: u64) -> bool {
	let Some(instance) = get_instance(id.to_owned()).await else {
		return false;
	};
	apply_refresh(&instance, status, state_command, generation).await;
	true
}

async fn apply_refresh(instance: &Instance, status: &str, state_command: &str, seen: u64) {
	let id = instance.instance_id.clone();
	if seen != generation(&id) {
		return;
	}
	match shell::run_text(status).await {
		TextResult::Skipped => {}
		TextResult::Line(line) => {
			if seen == generation(&id) {
				apply_title(instance, &line).await;
			}
		}
		TextResult::Failed(err) => {
			log::warn!("title command failed: {err}");
			if seen == generation(&id) {
				apply_title(instance, "!").await;
			}
		}
	}
	if seen != generation(&id) {
		return;
	}
	match shell::run_text(state_command).await {
		TextResult::Skipped => {}
		TextResult::Line(line) => match shell::parse_state(&line) {
			Some(state) if seen == generation(&id) => apply_state(instance, state).await,
			Some(_) => {}
			None => log::warn!("state command printed {line:?}, expected 0 or 1"),
		},
		TextResult::Failed(err) => log::warn!("state command failed: {err}"),
	}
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
