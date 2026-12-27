//! Ход долгих работ. Интерфейс даёт работе номер, спрашивает по нему состояние и может её отменить.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

struct Job { stage: String, done: usize, all: usize, stop: bool }
static JOBS: Mutex<Option<HashMap<u64, Job>>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut HashMap<u64, Job>) -> T) -> T { f(JOBS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new)) }

/// Записывает состояние. Ложь в ответе значит, что работу отменили.
pub fn set(id: u64, stage: &str, done: usize, all: usize) -> bool {
    if id == 0 { return true }
    with(|m| { let j = m.entry(id).or_insert(Job { stage: String::new(), done: 0, all: 0, stop: false }); (j.stage, j.done, j.all) = (stage.into(), done, all); !j.stop })
}
pub fn stopped(id: u64) -> bool { with(|m| m.get(&id).is_some_and(|j| j.stop)) }
pub fn cancel(id: u64) { set(id, "cancel", 0, 0); with(|m| if let Some(j) = m.get_mut(&id) { j.stop = true }) }
pub fn done(id: u64) { with(|m| { m.remove(&id); }) }
pub fn get(id: u64) -> Value { with(|m| m.get(&id).map_or(Value::Null, |j| json!({ "stage": j.stage, "done": j.done, "all": j.all }))) }
