//! Questions the agent asks the user.

use serde::{Deserialize, Serialize};

use crate::{Error, QuestionId, Result, SubagentId};

/// The agent wants the user to decide something, with one or more questions answered together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct QuestionRequest {
    /// Identifier to answer with.
    pub id: QuestionId,
    /// The subagent that asks, or `None` if the main agent does.
    pub subagent: Option<SubagentId>,
    /// Whether the agent is paused until it gets an answer. Otherwise it goes on, may even end
    /// its turn, and reads the answers as an ordinary message of the user.
    pub blocking: bool,
    /// What it asks, in order. Never empty.
    pub questions: Vec<Question>,
}

/// One question. The user can always write an answer of their own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Question {
    /// A few words that name the topic, if the provider gives them.
    pub header: Option<String>,
    /// The question itself.
    pub text: String,
    /// Suggested answers. Empty if the agent expects free text.
    pub options: Vec<QuestionOption>,
    /// Whether several answers can be chosen.
    pub multiple: bool,
}

/// A suggested answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct QuestionOption {
    /// The answer.
    pub label: String,
    /// What choosing it means, if the provider says so.
    pub description: Option<String>,
}

/// What the user says to a [`QuestionRequest`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum QuestionReply {
    /// The user answered.
    Answered {
        /// For each question, in order, the labels chosen and the text written. Empty for a
        /// question left without an answer.
        answers: Vec<Vec<String>>,
    },
    /// The user does not want to answer. The agent is told and continues.
    Declined,
}

impl QuestionReply {
    /// Removes blank answers. A reply with no answers left counts as declined.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidAnswers`] if the answers do not match the questions.
    pub fn checked(self, questions: &[Question]) -> Result<Self> {
        let Self::Answered { mut answers } = self else {
            return Ok(self);
        };
        for answer in &mut answers {
            answer.retain(|text| !text.trim().is_empty());
        }
        let matches = answers.len() == questions.len()
            && answers
                .iter()
                .zip(questions)
                .all(|(answer, question)| question.multiple || answer.len() <= 1);
        if !matches {
            return Err(Error::InvalidAnswers);
        }
        if answers.iter().all(Vec::is_empty) {
            return Ok(Self::Declined);
        }
        Ok(Self::Answered { answers })
    }

    /// The answered questions with their answers, as a message of the conversation. `None` if
    /// the user declined.
    pub fn as_message(&self, questions: &[Question]) -> Option<String> {
        let Self::Answered { answers } = self else {
            return None;
        };
        let answered: Vec<_> = questions
            .iter()
            .zip(answers)
            .filter(|(_, answer)| !answer.is_empty())
            .map(|(question, answer)| format!("{}\n{}", question.text, answer.join(", ")))
            .collect();
        Some(answered.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(text: &str, multiple: bool) -> Question {
        Question {
            header: None,
            text: text.into(),
            options: Vec::new(),
            multiple,
        }
    }

    fn answered(answers: &[&[&str]]) -> QuestionReply {
        let owned = |answer: &&[&str]| answer.iter().map(|text| (*text).to_owned()).collect();
        QuestionReply::Answered {
            answers: answers.iter().map(owned).collect(),
        }
    }

    #[test]
    fn accepts_only_answers_that_match_the_questions() {
        let questions = [question("Color?", false), question("Fruits?", true)];
        let check = |answers: &[&[&str]]| answered(answers).checked(&questions);

        assert!(matches!(check(&[&["Red"]]), Err(Error::InvalidAnswers)));
        assert!(matches!(
            check(&[&["Red", "Blue"], &[]]),
            Err(Error::InvalidAnswers)
        ));
        assert_eq!(
            check(&[&["Red", " "], &["Fig", "Pear"]]).expect("valid"),
            answered(&[&["Red"], &["Fig", "Pear"]])
        );
        assert_eq!(
            check(&[&[], &[" "]]).expect("valid"),
            QuestionReply::Declined
        );
    }

    #[test]
    fn the_message_leaves_out_unanswered_questions() {
        let questions = [
            question("Color?", false),
            question("Size?", false),
            question("Fruits?", true),
        ];
        assert_eq!(
            answered(&[&["Red"], &[], &["Fig", "Pear"]]).as_message(&questions),
            Some("Color?\nRed\n\nFruits?\nFig, Pear".to_owned())
        );
        assert_eq!(QuestionReply::Declined.as_message(&questions), None);
    }
}
