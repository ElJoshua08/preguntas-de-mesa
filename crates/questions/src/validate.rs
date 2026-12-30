use std::collections::HashMap;
use std::fmt;

use game_core::QuestionId;

use crate::{Question, Status};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub id: QuestionId,
    pub what: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.id.0, self.what)
    }
}

/// Lowercase, without accents or punctuation, so near-identical texts compare equal.
fn normalized(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        match c {
            'á' | 'à' | 'â' | 'ä' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'ö' => out.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => out.push('u'),
            c if c.is_alphanumeric() => out.push(c),
            _ if !out.ends_with(' ') => out.push(' '),
            _ => {}
        }
    }
    out.trim().to_owned()
}

pub fn validate(questions: &[Question]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut ids: HashMap<&str, ()> = HashMap::new();
    let mut texts: HashMap<String, &str> = HashMap::new();

    for q in questions {
        let mut report = |what: String| {
            problems.push(Problem {
                id: q.id.clone(),
                what,
            })
        };

        if ids.insert(&q.id.0, ()).is_some() {
            report("the id is repeated".into());
        }
        if let Some(other) = texts.insert(normalized(&q.text), &q.id.0) {
            report(format!("asks the same as {other}"));
        }
        for (field, value) in [
            ("id", &q.id.0),
            ("text", &q.text),
            ("answer", &q.answer),
            ("note", &q.note),
        ] {
            if value.trim().is_empty() {
                report(format!("{field} is empty"));
            } else if value.trim() != value {
                report(format!("{field} has spaces around it"));
            }
        }
        if !(q.text.starts_with('¿') && q.text.ends_with('?')) {
            report("the text is not a question between ¿ and ?".into());
        }
        if q.wrong_options.len() != 2 {
            report(format!(
                "has {} wrong options instead of 2",
                q.wrong_options.len()
            ));
        }
        let mut options: Vec<String> = q.wrong_options.iter().map(|o| normalized(o)).collect();
        options.push(normalized(&q.answer));
        options.extend(q.accepted.iter().map(|a| normalized(a)));
        if options.iter().any(String::is_empty) {
            report("an option is empty".into());
        }
        options.sort();
        if options.windows(2).any(|w| w[0] == w[1]) {
            report("two of its options or accepted answers are the same".into());
        }
        if q.status == Status::Reviewed
            && !q
                .source_url
                .as_deref()
                .is_some_and(|u| u.starts_with("https://"))
        {
            report("is reviewed but has no source".into());
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use game_core::{Category, Difficulty};

    use super::*;
    use crate::bundled;

    fn question(id: &str, text: &str) -> Question {
        Question {
            id: id.into(),
            category: Category::Science,
            difficulty: Difficulty::Easy,
            text: text.into(),
            answer: "Tres".into(),
            accepted: vec!["3".into()],
            wrong_options: vec!["Uno".into(), "Dos".into()],
            note: "Una nota.".into(),
            source_url: None,
            status: Status::Draft,
        }
    }

    fn problems(change: impl FnOnce(&mut Question)) -> usize {
        let mut q = question("a", "¿Uno?");
        change(&mut q);
        validate(&[q]).len()
    }

    #[test]
    fn the_bundled_content_is_valid() {
        let found: Vec<String> = validate(&bundled())
            .iter()
            .map(Problem::to_string)
            .collect();
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    #[test]
    fn every_category_has_questions_of_every_difficulty() {
        let questions = bundled();
        for category in Category::ALL {
            for difficulty in Difficulty::Easy.nearest() {
                assert!(
                    questions
                        .iter()
                        .any(|q| q.category == category && q.difficulty == difficulty),
                    "{category:?} {difficulty:?}"
                );
            }
        }
    }

    #[test]
    fn a_correct_question_has_no_problems() {
        assert_eq!(problems(|_| {}), 0);
    }

    #[test]
    fn mistakes_are_found() {
        assert_eq!(problems(|q| q.note.clear()), 1);
        assert_eq!(problems(|q| q.answer = " Tres".into()), 1);
        assert_eq!(problems(|q| q.text = "Uno".into()), 1);
        assert_eq!(problems(|q| q.wrong_options = vec!["Uno".into()]), 1);
        assert_eq!(problems(|q| q.wrong_options[0] = "tres".into()), 1);
        assert_eq!(problems(|q| q.status = Status::Reviewed), 1);
    }

    #[test]
    fn repeated_ids_and_texts_are_found() {
        assert_eq!(
            validate(&[question("a", "¿Qué?"), question("a", "¿Cuál?")]).len(),
            1
        );
        assert_eq!(
            validate(&[question("a", "¿Qué día?"), question("b", "¿que dia?")]).len(),
            1
        );
    }

    #[test]
    fn options_are_shuffled_by_the_seed_and_keep_track_of_the_answer() {
        let q = question("a", "¿Uno?");
        let mut orders = std::collections::BTreeSet::new();
        for seed in 0..6 {
            let (options, correct) = q.options(seed);
            assert_eq!(options[correct], "Tres");
            orders.insert(options);
        }
        assert_eq!(orders.len(), 6);
    }
}
