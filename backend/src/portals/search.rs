//! Recherche dans un portail : mots repliés (sans accents ni casse), tous présents, et l'extrait autour du premier.

use serde::Deserialize;
use serde_json::{json, Value};

const MAX_WORDS: usize = 8;
/// Caractères montrés avant et après le mot trouvé.
const BEFORE: usize = 60;
const AFTER: usize = 140;

#[derive(Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
}

impl SearchQuery {
    pub fn words(&self) -> Vec<String> {
        let q: String = self.q.chars().take(200).collect();
        let w: Vec<String> = crate::classes::fold(&q).split_whitespace().take(MAX_WORDS).map(str::to_string).collect();
        // Une seule lettre trouverait tout.
        if w.iter().map(|x| x.chars().count()).sum::<usize>() < 2 { vec![] } else { w }
    }
}

/// Un résultat : titre, adresse, et l'extrait découpé (`before`, `match`, `after`) quand le texte contient un mot.
pub fn hit(key: &str, title: &str, text: &str, words: &[String], path: Option<&String>) -> Value {
    let mut v = json!({ "key": key, "title": title, "path": path });
    let chars: Vec<char> = text.chars().collect();
    // Replié caractère par caractère : les positions restent celles du texte d'origine.
    let folded: Vec<char> = chars.iter().map(|c| crate::classes::fold(&c.to_string()).chars().next().unwrap_or(*c)).collect();
    let found = words.iter().find_map(|w| {
        let w: Vec<char> = w.chars().collect();
        folded.windows(w.len()).position(|x| x == w.as_slice()).map(|at| (at, w.len()))
    });
    if let Some((at, len)) = found {
        let mut from = at.saturating_sub(BEFORE);
        // Coupe au début d'un mot.
        if from > 0 {
            from = (from..at).find(|i| chars[*i].is_whitespace()).map_or(from, |i| i + 1);
        }
        let to = (at + len + AFTER).min(chars.len());
        let part = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
        v["before"] = json!(format!("{}{}", if from > 0 { "…" } else { "" }, part(from, at)));
        v["match"] = json!(part(at, at + len));
        v["after"] = json!(format!("{}{}", part(at + len, to), if to < chars.len() { "…" } else { "" }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_without_accents_and_cuts_around_the_word() {
        let q = |s: &str| SearchQuery { q: s.into() }.words();
        assert_eq!(q("  Théorème  LIMITE "), vec!["theoreme", "limite"]);
        assert!(q("a").is_empty() && q("").is_empty());
        let text = format!("{} Le Théorème des œufs {}", "mot ".repeat(40), "x".repeat(300));
        let h = hit("k", "T", &text, &q("theoreme"), None);
        assert_eq!(h["match"], "Théorème");
        assert!(h["before"].as_str().unwrap().starts_with("…mot") && h["before"].as_str().unwrap().ends_with("Le "));
        assert!(h["after"].as_str().unwrap().starts_with(" des œufs") && h["after"].as_str().unwrap().ends_with('…'));
        assert!(hit("k", "Limite", "rien", &q("limite"), None).get("match").is_none());
    }
}
