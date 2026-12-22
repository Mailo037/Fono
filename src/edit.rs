//! Caret and selection of a single line of text. Positions are bytes.
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caret {
    /// Where a selection started.
    pub from: usize,
    /// Where typing happens.
    pub at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

impl Caret {
    pub fn end(text: &str) -> Self {
        Self { from: text.len(), at: text.len() }
    }

    pub fn all(text: &str) -> Self {
        Self { from: 0, at: text.len() }
    }

    /// The same caret for a text that may have changed meanwhile.
    pub fn fit(self, text: &str) -> Self {
        let fit = |mut at: usize| {
            at = at.min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            at
        };
        Self { from: fit(self.from), at: fit(self.at) }
    }

    pub fn range(self) -> Range<usize> {
        self.from.min(self.at)..self.from.max(self.at)
    }

    /// `extend` keeps the start of the selection.
    pub fn place(&mut self, at: usize, extend: bool) {
        self.at = at;
        if !extend {
            self.from = at;
        }
    }

    pub fn step(&mut self, text: &str, step: Step, extend: bool) {
        let range = self.range();
        // Without Shift, an arrow first leaves the selection.
        let to = match step {
            Step::Left if !extend && !range.is_empty() => range.start,
            Step::Right if !extend && !range.is_empty() => range.end,
            _ => target(text, self.at, step),
        };
        self.place(to, extend);
    }

    /// Selects the word around a position, or the single character there.
    pub fn word(&mut self, text: &str, at: usize) {
        let letter = |c: char| c.is_alphanumeric();
        let inside = text[at..].chars().next().is_some_and(letter);
        let before = text[..at].chars().next_back().is_some_and(letter);
        if inside || before {
            self.from = text[..at].rfind(|c| !letter(c))
                .map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
            self.at = text[at..].find(|c| !letter(c)).map_or(text.len(), |i| at + i);
        } else {
            self.from = at;
            self.at = target(text, at, Step::Right);
        }
    }

    pub fn insert(&mut self, text: &mut String, new: &str) {
        let range = self.range();
        text.replace_range(range.clone(), new);
        self.place(range.start + new.len(), false);
    }

    /// Removes the selection, or what lies between the caret and a step.
    pub fn delete(&mut self, text: &mut String, step: Step) {
        if self.range().is_empty() {
            self.at = target(text, self.at, step);
        }
        self.insert(text, "");
    }
}

fn target(text: &str, at: usize, step: Step) -> usize {
    let (left, right) = (&text[..at], &text[at..]);
    match step {
        Step::Start => 0,
        Step::End => text.len(),
        Step::Left => left.char_indices().next_back().map_or(0, |(i, _)| i),
        Step::Right => at + right.chars().next().map_or(0, char::len_utf8),
        Step::WordLeft => {
            let end = left.trim_end_matches(|c: char| !c.is_alphanumeric());
            end.trim_end_matches(char::is_alphanumeric).len()
        }
        Step::WordRight => {
            let rest = right.trim_start_matches(char::is_alphanumeric);
            text.len() - rest.trim_start_matches(|c: char| !c.is_alphanumeric()).len()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_selects_and_replaces() {
        let mut text = String::from("Mein кот 3");
        let mut c = Caret::end(&text);
        c.step(&text, Step::Left, false);
        c.step(&text, Step::WordLeft, true);
        assert_eq!(&text[c.range()], "кот ");
        c.insert(&mut text, "Hund ");
        assert_eq!((text.as_str(), c.range()), ("Mein Hund 3", 10..10));
        c.step(&text, Step::Start, true);
        // The arrow leaves the selection at its right end.
        c.step(&text, Step::Right, false);
        assert_eq!(c.at, 10);
        c.delete(&mut text, Step::WordLeft);
        assert_eq!(text, "Mein 3");
        c.delete(&mut text, Step::Right);
        assert_eq!(text, "Mein ");
        c.delete(&mut text, Step::Right);
        c = Caret::all(&text);
        c.delete(&mut text, Step::Left);
        assert_eq!((text.as_str(), c), ("", Caret::default()));
        c.delete(&mut text, Step::Left);
        c.step(&text, Step::WordRight, true);
        assert_eq!(c, Caret::default());
    }

    #[test]
    fn finds_words_and_fits_changed_text() {
        let text = "ab-кот 🎤 x";
        let word = |at: usize| {
            let mut c = Caret::default();
            c.word(text, at);
            &text[c.range()]
        };
        assert_eq!((word(0), word(2), word(5), word(9)), ("ab", "ab", "кот", "кот"));
        assert_eq!((word(10), word(text.len())), ("🎤", "x"));
        assert_eq!(Caret { from: 11, at: 99 }.fit(text), Caret { from: 10, at: text.len() });
        assert_eq!(Caret { from: 4, at: 4 }.fit("кот").at, 4);
        assert_eq!(Caret { from: 3, at: 3 }.fit("кот").at, 2);
    }
}
