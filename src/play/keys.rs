//! Whether the key that a line offers does something: the log tells of every press after which the same line still stands.

use super::*;

/// So long a line may stand after its key went down before the log tells.
const ANSWER: f64 = 1.0;

#[derive(Default)]
pub(super) struct Answers {
    /// The line and the keys of the frame before.
    line: String,
    down: [bool; 2],
    /// What was offered under a key when it went down, and when that was.
    asked: [Option<(String, f64)>; 2],
}

/// What a line offers under a key: of `E  TALK · F  STEAL` under E it is `E  TALK`.
fn offer<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(" · ").find(|part| part.trim_start_matches("HOLD ").strip_prefix(key).is_some_and(|rest| rest.starts_with("  ")))
}

impl Answers {
    /// `keys` are those that went out the frame before. One line at a time comes back; it may be a line that is meant to stay, as in a
    /// shop where one buys a second time, so whoever reads the log looks at what else happened.
    pub fn watch(&mut self, keys: &[KeyCode], line: &str, now: f64) -> Option<String> {
        let mut told = None;
        for (i, (code, key)) in [(KeyCode::KeyE, "E"), (KeyCode::KeyF, "F")].into_iter().enumerate() {
            let down = keys.contains(&code);
            if down && !self.down[i] {
                self.asked[i] = offer(&self.line, key).map(|part| (part.to_owned(), now));
            }
            self.down[i] = down;
            let Some((part, since)) = &self.asked[i] else { continue };
            if offer(line, key) != Some(part.as_str()) {
                self.asked[i] = None;
            } else if !down && now - since >= ANSWER {
                told = Some(format!("KEY WITHOUT ANSWER '{part}'"));
                self.asked[i] = None;
            }
        }
        if self.line != line {
            line.clone_into(&mut self.line);
        }
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_stands_after_its_key_is_told_once_and_one_that_goes_is_not() {
        let mut answers = Answers::default();
        let line = "E  TALK · F  STEAL";
        assert_eq!(answers.watch(&[], line, 0.0), None);
        assert_eq!(answers.watch(&[KeyCode::KeyE], line, 0.1), None);
        assert_eq!(answers.watch(&[], line, 0.5), None);
        assert_eq!(answers.watch(&[], line, 1.2), Some("KEY WITHOUT ANSWER 'E  TALK'".into()));
        assert_eq!(answers.watch(&[], line, 3.0), None);
        // The car is taken, and what E then offers was not asked for.
        assert_eq!(answers.watch(&[KeyCode::KeyF], "F  GET OUT", 4.0), None);
        assert_eq!(answers.watch(&[], "F  GET OUT", 6.0), None);
    }

    #[test]
    fn a_key_that_is_held_has_until_it_is_let_go() {
        let mut answers = Answers::default();
        let line = "HOLD F  JACK THE MOTE HATCH";
        answers.watch(&[], line, 0.0);
        assert_eq!(answers.watch(&[KeyCode::KeyF], line, 0.1), None);
        assert_eq!(answers.watch(&[KeyCode::KeyF], line, 2.0), None);
        assert_eq!(answers.watch(&[], line, 2.1), Some(format!("KEY WITHOUT ANSWER '{line}'")));
    }
}
