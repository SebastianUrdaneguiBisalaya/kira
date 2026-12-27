//! Questions of the agent, which the protocol sends as a form.

use kira_core::{Question, QuestionOption, QuestionReply};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// End of the name of the field where the user writes an answer that is not in the options. Each
/// CLI has its own.
const OTHER: [&str; 2] = ["_other", "_custom"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    mode: Option<String>,
    #[serde(default)]
    message: String,
    requested_schema: Option<Schema>,
}

#[derive(Deserialize)]
struct Schema {
    #[serde(default)]
    properties: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Property {
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    description: Option<String>,
    format: Option<String>,
    one_of: Option<Vec<Entry>>,
    items: Option<Items>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Items {
    any_of: Option<Vec<Entry>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Entry {
    #[serde(rename = "const")]
    value: String,
    title: Option<String>,
    description: Option<String>,
}

impl Entry {
    fn label(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.value)
    }
}

/// Where the answer to a question goes.
#[derive(Clone, Debug, PartialEq)]
struct Field {
    name: String,
    options: Vec<Entry>,
    multiple: bool,
    /// The field for an answer that is not in the options.
    other: Option<String>,
}

/// A form that Kira can show as questions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Form(Vec<Field>);

/// Reads a form. `None` if it asks for something that is not a question with options or a text:
/// the agent is then told that the user declined.
pub(crate) fn read(params: &Value) -> Option<(Form, Vec<Question>)> {
    let request = Request::deserialize(params).ok()?;
    if request.mode.is_some_and(|mode| mode != "form") {
        return None;
    }
    let properties = request.requested_schema?.properties;
    let mut names: Vec<_> = properties
        .keys()
        .filter(|name| !is_other(name, &properties))
        .collect();
    // The object is sorted by name, which puts `q10` before `q2`.
    names.sort_by_key(|name| (name.len(), *name));

    let mut fields = Vec::with_capacity(names.len());
    let mut questions = Vec::with_capacity(names.len());
    for name in names {
        let property = Property::deserialize(properties.get(name)?).ok()?;
        let (options, multiple) = match (property.kind.as_str(), property.one_of, property.items) {
            // Answers are kept in the history, where a secret must never be.
            ("string", ..) if property.format.as_deref() == Some("password") => return None,
            ("string", options, _) => (options.unwrap_or_default(), false),
            ("array", _, Some(items)) => (items.any_of?, true),
            _ => return None,
        };
        let shown = options.iter().map(|option| QuestionOption {
            label: option.label().to_owned(),
            description: option.description.clone(),
        });
        // With both, the title only says what the question is about.
        let (header, text) = match (property.title, property.description) {
            (Some(title), Some(description)) => (Some(title), description),
            (title, description) => {
                let text = title.or(description);
                (None, text.unwrap_or_else(|| request.message.clone()))
            }
        };
        questions.push(Question {
            header,
            text,
            options: shown.collect(),
            multiple,
        });
        fields.push(Field {
            other: OTHER
                .map(|other| format!("{name}{other}"))
                .into_iter()
                .find(|other| properties.contains_key(other)),
            name: name.clone(),
            options,
            multiple,
        });
    }
    (!fields.is_empty()).then_some((Form(fields), questions))
}

/// Whether the field takes the answer written for another one.
fn is_other(name: &str, properties: &Map<String, Value>) -> bool {
    OTHER.iter().any(|other| {
        name.strip_suffix(other)
            .is_some_and(|question| properties.contains_key(question))
    })
}

/// The answer for the CLI when the user does not want to answer.
pub(crate) fn declined() -> Value {
    json!({ "action": "decline" })
}

impl Form {
    /// The answer for the CLI.
    pub(crate) fn fill(&self, reply: &QuestionReply) -> Value {
        let QuestionReply::Answered { answers } = reply else {
            return declined();
        };
        let mut content = Map::new();
        for (field, answer) in self.0.iter().zip(answers) {
            let mut chosen = Vec::new();
            let mut written = Vec::new();
            for text in answer {
                match field.options.iter().find(|option| option.label() == text) {
                    Some(option) => chosen.push(option.value.as_str()),
                    None => written.push(text.as_str()),
                }
            }
            if !written.is_empty() {
                let written = written.join(", ");
                if let Some(other) = &field.other {
                    content.insert(other.clone(), written.into());
                } else if field.options.is_empty() {
                    content.insert(field.name.clone(), written.into());
                }
            }
            if field.multiple {
                if !chosen.is_empty() {
                    content.insert(field.name.clone(), chosen.into());
                }
            } else if let Some(value) = chosen.first() {
                content.insert(field.name.clone(), (*value).into());
            }
        }
        json!({ "action": "accept", "content": content })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(answers: &[&[&str]]) -> QuestionReply {
        let owned = |answer: &&[&str]| answer.iter().map(|text| (*text).to_owned()).collect();
        QuestionReply::Answered {
            answers: answers.iter().map(owned).collect(),
        }
    }

    #[test]
    fn turns_a_form_into_questions_and_back() {
        let form = json!({ "mode": "form", "message": "Asks", "requestedSchema": { "properties": {
            "q10": { "type": "string", "title": "Name?" },
            "q1": { "type": "string", "title": "Color?", "oneOf": [
                { "const": "1", "title": "Red" }, { "const": "2", "title": "Blue" } ] },
            "q1_other": { "type": "string", "title": "Other" },
            "q2": { "type": "array", "title": "Fruits?", "items": { "anyOf": [
                { "const": "a", "title": "Fig" }, { "const": "b", "title": "Pear" } ] } },
        } } });
        let (form, questions) = read(&form).expect("questions");
        let texts: Vec<_> = questions.iter().map(|question| &question.text).collect();
        assert_eq!(texts, ["Color?", "Fruits?", "Name?"]);
        assert!(questions[1].multiple && !questions[0].multiple);

        assert_eq!(
            form.fill(&answered(&[&["Blue"], &["Fig", "Pear"], &["Kira"]])),
            json!({ "action": "accept", "content": { "q1": "2", "q2": ["a", "b"], "q10": "Kira" } })
        );
        assert_eq!(
            form.fill(&answered(&[&["Green"], &[], &[]])),
            json!({ "action": "accept", "content": { "q1_other": "Green" } })
        );
        assert_eq!(form.fill(&QuestionReply::Declined), declined());
    }

    #[test]
    fn does_not_show_what_is_not_a_question() {
        let form =
            |property: Value| json!({ "requestedSchema": { "properties": { "a": property } } });
        assert!(read(&form(json!({ "type": "string", "format": "password" }))).is_none());
        assert!(read(&form(json!({ "type": "boolean" }))).is_none());
        assert!(read(&json!({ "mode": "url", "url": "https://example.com" })).is_none());
        assert!(read(&json!({ "requestedSchema": { "properties": {} } })).is_none());
    }
}
