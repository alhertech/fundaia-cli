use serde_json::{Map, Value};

#[derive(Debug, PartialEq, Eq)]
pub struct Fields {
    wanted: Vec<Vec<String>>,
}

impl Fields {
    pub fn read(text: &str) -> Self {
        Self {
            wanted: text
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(|name| name.split('.').map(str::to_owned).collect())
                .collect(),
        }
    }

    pub fn of(&self, value: &Value) -> Value {
        let wanted: Vec<&[String]> = self.wanted.iter().map(Vec::as_slice).collect();
        picked(value, &wanted)
    }

    pub fn missing_in(&self, value: &Value) -> Option<Vec<String>> {
        (has_rows(value) && is_empty(&self.of(value))).then(|| names_in(value))
    }
}

fn picked(value: &Value, wanted: &[&[String]]) -> Value {
    match value {
        Value::Array(items) => items.iter().map(|item| picked(item, wanted)).collect(),
        Value::Object(fields) => {
            let here = picked_here(fields, wanted);
            if here.is_empty() {
                Value::Object(picked_below(fields, wanted))
            } else {
                Value::Object(here)
            }
        }
        _ => Value::Null,
    }
}

fn picked_here(fields: &Map<String, Value>, wanted: &[&[String]]) -> Map<String, Value> {
    fields
        .iter()
        .filter_map(|(name, value)| {
            let rest: Vec<&[String]> = wanted
                .iter()
                .filter_map(|path| path.split_first())
                .filter(|(first, _)| *first == name)
                .map(|(_, rest)| rest)
                .collect();
            if rest.is_empty() {
                return None;
            }
            let kept = if rest.iter().any(|path| path.is_empty()) {
                value.clone()
            } else {
                picked(value, &rest)
            };
            Some((name.clone(), kept))
        })
        .collect()
}

fn picked_below(fields: &Map<String, Value>, wanted: &[&[String]]) -> Map<String, Value> {
    fields
        .iter()
        .map(|(name, value)| (name.clone(), picked(value, wanted)))
        .filter(|(_, kept)| !is_empty(kept))
        .collect()
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.iter().all(is_empty),
        Value::Object(fields) => fields.is_empty(),
        _ => false,
    }
}

fn has_rows(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(has_rows),
        Value::Object(fields) => !fields.is_empty(),
        _ => false,
    }
}

fn names_in(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.first().map(names_in).unwrap_or_default(),
        Value::Object(fields) => fields.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chosen(names: &str, value: &Value) -> Value {
        Fields::read(names).of(value)
    }

    #[test]
    fn it_should_keep_the_named_fields_of_every_row() {
        let rows = json!([{ "id": 1, "name": "a", "x": 0 }, { "id": 2, "name": "b", "x": 0 }]);
        assert_eq!(
            chosen("id, name", &rows),
            json!([{ "id": 1, "name": "a" }, { "id": 2, "name": "b" }])
        );
    }

    #[test]
    fn it_should_look_inside_a_page_that_wraps_its_rows() {
        let page = json!({ "services": [{ "slug": "api", "x": 0 }], "edges": [{ "from": 1 }] });
        assert_eq!(
            chosen("slug", &page),
            json!({ "services": [{ "slug": "api" }] })
        );
    }

    #[test]
    fn it_should_follow_a_dotted_name() {
        let detail = json!({ "service": { "id": 1, "name": "api" }, "domains": [] });
        assert_eq!(
            chosen("service.name", &detail),
            json!({ "service": { "name": "api" } })
        );
    }

    #[test]
    fn it_should_keep_a_field_whose_value_is_null() {
        assert_eq!(
            chosen("message", &json!({ "message": null, "x": 1 })),
            json!({ "message": null })
        );
    }

    #[test]
    fn it_should_name_what_there_is_when_nothing_matches() {
        let rows = json!([{ "id": 1, "name": "a" }]);
        assert_eq!(
            Fields::read("nombre").missing_in(&rows),
            Some(vec!["id".to_owned(), "name".to_owned()])
        );
    }

    #[test]
    fn it_should_find_nothing_missing_in_an_empty_list() {
        assert_eq!(Fields::read("nombre").missing_in(&json!([])), None);
    }
}
