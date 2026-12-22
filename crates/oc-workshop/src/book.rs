//! What is fitted to each of his own cars, by the car's number: the workshop's part of the save.

use crate::tune::Tune;
use serde_json::Value;
use std::collections::BTreeMap;

/// Our key in the save.
pub const KEY: &str = "workshop";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book(pub BTreeMap<u32, Tune>);

impl Book {
    /// A car as the works made it needs no line.
    pub fn note(&mut self, car: u32, tune: &Tune) {
        if tune.is_standard() {
            self.0.remove(&car);
        } else {
            self.0.insert(car, tune.clone());
        }
    }
    /// Sold and wrecked cars go.
    pub fn keep(&mut self, his: impl Fn(u32) -> bool) {
        self.0.retain(|id, _| his(*id));
    }
    pub fn write(&self) -> Value {
        serde_json::to_value(&self.0).unwrap_or_default()
    }
    /// An unreadable part is a book without lines; an unreadable line is a car as the works made it.
    pub fn read(part: Option<&Value>) -> Book {
        let lines = part.and_then(Value::as_object).into_iter().flatten();
        let line = |(id, tune): (&String, &Value)| {
            let tune = serde_json::from_value::<Tune>(tune.clone()).ok()?.tidy();
            (!tune.is_standard()).then_some((id.parse().ok()?, tune))
        };
        Book(lines.filter_map(line).collect())
    }
}
