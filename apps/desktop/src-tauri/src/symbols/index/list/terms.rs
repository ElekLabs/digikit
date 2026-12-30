//! What a person typed, as the conditions on `x_search` that the views define for it
//! (`reader_views.search_query`).

use rusqlite::types::Value;

/// The trigram index finds a part of a word from this many characters on; a shorter term is compared.
const MIN_TERM: usize = 3;

pub(super) struct Terms {
    filter: String,
    filter_values: Vec<Value>,
    typed: String,
    words: Vec<String>,
    address: Option<i64>,
}

impl Terms {
    /// None when nothing is typed: nothing is narrowed then.
    pub(super) fn new(text: &str) -> Option<Self> {
        let terms: Vec<&str> = text.split_whitespace().collect();
        if terms.is_empty() {
            return None;
        }
        let mut filter = Vec::new();
        let mut values = Vec::new();
        let indexed: Vec<String> = terms
            .iter()
            .filter(|t| t.chars().count() >= MIN_TERM)
            .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
            .collect();
        if !indexed.is_empty() {
            filter.push("x_search MATCH ?".to_string());
            values.push(Value::Text(indexed.join(" ")));
        }
        for term in terms.iter().filter(|t| t.chars().count() < MIN_TERM) {
            filter.push(
                "(x_search.title LIKE ? ESCAPE '!' OR x_search.body LIKE ? ESCAPE '!')".into(),
            );
            let like = Value::Text(format!("%{}%", escape(term)));
            values.extend([like.clone(), like]);
        }
        Some(Self {
            filter: filter.join(" AND "),
            filter_values: values,
            typed: terms.join(" "),
            words: terms.iter().map(|term| term.to_string()).collect(),
            address: address(&terms),
        })
    }

    /// A SELECT of the matching rows of `x_search` of the kinds `kinds`: `columns`, then `best`, by how
    /// the row was found. A name comes first: 1 when it is what was typed, 2 when it starts with it, 3
    /// when it has every word of it. Then 4 for the rest of what is said of it, 5 for a string, and 6,
    /// last, for an AI note. The
    /// values of its parameters are added to `values`.
    pub(super) fn select(&self, columns: &str, kinds: &str, values: &mut Vec<Value>) -> String {
        let typed = escape(&self.typed);
        values.extend([Value::Text(typed.clone()), Value::Text(format!("{typed}%"))]);
        let in_title = vec!["x_search.title LIKE ? ESCAPE '!'"; self.words.len()].join(" AND ");
        values.extend(
            self.words
                .iter()
                .map(|word| Value::Text(format!("%{}%", escape(word)))),
        );
        values.extend(self.filter_values.iter().cloned());
        format!(
            "SELECT {columns}, CASE WHEN x_search.kind = 'string' THEN 5 WHEN x_search.kind = 'ai_note' THEN 6 \
             WHEN x_search.title LIKE ? ESCAPE '!' THEN 1 \
             WHEN x_search.title LIKE ? ESCAPE '!' THEN 2 \
             WHEN {in_title} THEN 3 ELSE 4 END AS best \
             FROM x_search WHERE x_search.kind {kinds} AND {}",
            self.filter
        )
    }

    /// The address that was typed, as `0x1c24e9`, `1c24e9` or `FUN_1c24e9`.
    pub(super) fn address(&self) -> Option<i64> {
        self.address
    }
}

fn address(terms: &[&str]) -> Option<i64> {
    let [term] = terms else { return None };
    let term = term.to_ascii_lowercase();
    let digits = term
        .strip_prefix("0x")
        .or_else(|| term.strip_prefix("fun_"))
        .unwrap_or(&term);
    i64::from_str_radix(digits, 16).ok()
}

fn escape(term: &str) -> String {
    term.replace('!', "!!")
        .replace('%', "!%")
        .replace('_', "!_")
}
