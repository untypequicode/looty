//! Finding one thing from what was typed: an id, its first characters, or a name.

use crate::text::clean;
use crate::Res;

/// Shortest start of an id accepted: `task list` shows 8 characters.
const MIN_PREFIX: usize = 6;

#[derive(Clone, Copy, PartialEq)]
pub enum Match {
    /// Id or whole name: for anything that writes.
    Exact,
    /// A part of the name is enough when only one fits.
    Part,
}

pub fn one<'a, T>(items: &'a [T], wanted: &str, how: Match, what: &str, id: impl Fn(&T) -> &str, name: impl Fn(&T) -> &str) -> Res<&'a T> {
    let wanted = wanted.trim();
    let low = wanted.to_lowercase();
    let is_id = low.len() >= MIN_PREFIX && low.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let by = |test: &dyn Fn(&T) -> bool| items.iter().filter(|i| test(i)).collect::<Vec<&T>>();
    let mut found = by(&|i| id(i).eq_ignore_ascii_case(wanted));
    if found.is_empty() {
        found = by(&|i| name(i).trim().to_lowercase() == low);
        // A name made of hexadecimal letters ("decade") may also start an id: both are shown.
        if is_id {
            for i in by(&|i| id(i).starts_with(&low)) {
                if !found.iter().any(|f| id(f) == id(i)) {
                    found.push(i);
                }
            }
        }
    }
    if found.is_empty() && how == Match::Part && !low.is_empty() {
        found = by(&|i| name(i).to_lowercase().contains(&low));
    }
    match found.as_slice() {
        [one] => Ok(one),
        [] => Err(format!("no {what} matches \"{wanted}\"").into()),
        many => {
            let mut list: String = many.iter().take(10).map(|i| format!("\n  {}  {}", id(i), clean(name(i)))).collect();
            if many.len() > 10 {
                list.push_str("\n  ...");
            }
            Err(format!("several {what}s match \"{wanted}\"; use an id:{list}").into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: [(&str, &str); 4] = [
        ("decade00-0000-4000-8000-000000000001", "Buy milk"),
        ("decade11-0000-4000-8000-000000000002", "Buy bread"),
        ("aaaaaaaa-0000-4000-8000-000000000003", "decade"),
        ("bbbbbbbb-0000-4000-8000-000000000004", "Call Zoé"),
    ];

    fn find(wanted: &str, how: Match) -> Result<&'static str, String> {
        one(&ITEMS, wanted, how, "task", |i| i.0, |i| i.1).map(|i| i.1).map_err(|e| e.to_string())
    }

    #[test]
    fn ids_and_names_find_one_item() {
        assert_eq!(find("decade00", Match::Exact), Ok("Buy milk"));
        assert_eq!(find("BBBBBBBB-0000-4000-8000-000000000004", Match::Exact), Ok("Call Zoé"));
        assert_eq!(find("call zoé", Match::Exact), Ok("Call Zoé"));
        assert_eq!(find("milk", Match::Part), Ok("Buy milk"));
    }

    #[test]
    fn nothing_is_guessed() {
        assert!(find("milk", Match::Exact).is_err());
        assert!(find("buy", Match::Part).unwrap_err().contains("several"));
        assert!(find("decade", Match::Exact).unwrap_err().contains("several"), "a name and the start of two ids");
        assert!(find("bbb", Match::Exact).is_err(), "too short for an id");
        assert!(find("", Match::Part).is_err());
    }
}
