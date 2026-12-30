use game_core::{Category, Difficulty, QuestionId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Reviewed,
    Reported,
}

impl Status {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Status::Draft => "draft",
            Status::Reviewed => "reviewed",
            Status::Reported => "reported",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub id: QuestionId,
    pub category: Category,
    pub difficulty: Difficulty,
    pub text: String,
    pub answer: String,
    #[serde(default)]
    pub accepted: Vec<String>,
    pub wrong_options: Vec<String>,
    pub note: String,
    pub source_url: Option<String>,
    pub status: Status,
}

impl Question {
    /// The three options in the order given by `seed`, and where the right one landed.
    pub fn options(&self, seed: u32) -> (Vec<String>, usize) {
        let mut options = vec![self.answer.clone()];
        options.extend(self.wrong_options.iter().cloned());
        let correct = seed as usize % options.len();
        options.swap(0, correct);
        if seed / 3 % 2 == 1 {
            let others: Vec<usize> = (0..options.len()).filter(|i| *i != correct).collect();
            if let [a, b] = others[..] {
                options.swap(a, b);
            }
        }
        (options, correct)
    }
}

const FILES: [(Category, &str); 6] = [
    (
        Category::Geography,
        include_str!("../../../content/questions/geography.json"),
    ),
    (
        Category::Entertainment,
        include_str!("../../../content/questions/entertainment.json"),
    ),
    (
        Category::History,
        include_str!("../../../content/questions/history.json"),
    ),
    (
        Category::Arts,
        include_str!("../../../content/questions/arts.json"),
    ),
    (
        Category::Science,
        include_str!("../../../content/questions/science.json"),
    ),
    (
        Category::Sports,
        include_str!("../../../content/questions/sports.json"),
    ),
];

/// The questions compiled into the binary, one file per category.
pub fn bundled() -> Vec<Question> {
    FILES
        .iter()
        .flat_map(|(category, json)| {
            serde_json::from_str::<Vec<Question>>(json)
                .unwrap_or_else(|e| panic!("content/questions/{}.json: {e}", category.id()))
        })
        .collect()
}
