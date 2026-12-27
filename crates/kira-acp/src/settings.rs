//! What a CLI lets the user choose for a session.

use serde::Deserialize;
use serde_json::Value;

/// The choices of a new session. A CLI without one of them leaves it empty.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// Models.
    pub models: Vec<Choice>,
    /// Levels of effort of the current model.
    pub efforts: Vec<Choice>,
    /// Everything the CLI said when it opened the session, for what is its own.
    pub raw: Value,
    model_option: Option<String>,
    effort_option: Option<String>,
}

/// One value of a setting.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Choice {
    /// The CLI's id.
    #[serde(rename = "value")]
    pub id: String,
    /// Name to show.
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    #[serde(default)]
    config_options: Vec<Value>,
}

#[derive(Deserialize)]
struct Select {
    id: String,
    category: String,
    options: Vec<Entry>,
}

/// A CLI may put its choices in groups.
#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    One(Choice),
    Group { options: Vec<Choice> },
}

impl Settings {
    /// Reads the answer that opened a session or changed a setting.
    pub(crate) fn read(answer: Value) -> Self {
        let mut found = Self::default();
        let options =
            Options::deserialize(&answer).map_or_else(|_| Vec::new(), |o| o.config_options);
        // One by one: a kind of setting Kira does not know must not hide the others.
        for option in options {
            let Ok(select) = serde_json::from_value::<Select>(option) else {
                continue;
            };
            let choices = select.options.into_iter().flat_map(|entry| match entry {
                Entry::One(choice) => vec![choice],
                Entry::Group { options } => options,
            });
            match select.category.as_str() {
                "model" => {
                    found.models = choices.collect();
                    found.model_option = Some(select.id);
                }
                "thought_level" => {
                    found.efforts = choices.collect();
                    found.effort_option = Some(select.id);
                }
                _ => {}
            }
        }
        found.raw = answer;
        found
    }

    /// The setting that chooses this model, if there is such a model.
    pub(crate) fn model_option(&self, model: &str) -> Option<&str> {
        option_with(&self.models, self.model_option.as_deref(), model)
    }

    /// The setting that chooses this effort, if the current model accepts it.
    pub(crate) fn effort_option(&self, effort: &str) -> Option<&str> {
        option_with(&self.efforts, self.effort_option.as_deref(), effort)
    }
}

fn option_with<'a>(choices: &[Choice], option: Option<&'a str>, id: &str) -> Option<&'a str> {
    option.filter(|_| choices.iter().any(|choice| choice.id == id))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn finds_the_settings_by_what_they_are_for() {
        let settings = Settings::read(json!({ "sessionId": "s", "configOptions": [
            { "id": "beta", "category": "other", "type": "boolean", "currentValue": true },
            { "id": "m", "category": "model", "type": "select", "options": [
                { "group": "g", "name": "G", "options": [{ "value": "a", "name": "A" }] },
            ] },
            { "id": "think", "category": "thought_level", "type": "select", "options": [
                { "value": "low", "name": "Low" },
            ] },
        ] }));
        assert_eq!(settings.model_option("a"), Some("m"));
        assert_eq!(settings.model_option("b"), None);
        assert_eq!(settings.effort_option("low"), Some("think"));
        assert_eq!(settings.effort_option("max"), None);

        let none = Settings::read(Value::Null);
        assert!(none.models.is_empty() && none.model_option("a").is_none());
    }
}
