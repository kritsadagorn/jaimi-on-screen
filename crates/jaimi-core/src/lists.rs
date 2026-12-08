//! The shopping list and the to-do list, kept in lists.txt in the data folder:
//!
//! ```text
//! # lists v1
//! buy milk
//! do send the report
//! ```

use crate::List;

pub const MAX_ITEMS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    pub shopping: Vec<String>,
    pub todo: Vec<String>,
}

impl Lists {
    pub fn parse(text: &str) -> Self {
        let mut l = Lists::default();
        for line in text.lines() {
            if let Some(x) = line.strip_prefix("buy ") {
                l.add(List::Shopping, x);
            } else if let Some(x) = line.strip_prefix("do ") {
                l.add(List::Todo, x);
            }
        }
        l
    }

    pub fn render(&self) -> String {
        let mut s = String::from("# lists v1\n");
        for x in &self.shopping {
            s.push_str(&format!("buy {x}\n"));
        }
        for x in &self.todo {
            s.push_str(&format!("do {x}\n"));
        }
        s
    }

    pub fn items(&self, list: List) -> &[String] {
        match list {
            List::Shopping => &self.shopping,
            List::Todo => &self.todo,
        }
    }

    fn items_mut(&mut self, list: List) -> &mut Vec<String> {
        match list {
            List::Shopping => &mut self.shopping,
            List::Todo => &mut self.todo,
        }
    }

    /// False if it is there already, empty, or the list is full.
    pub fn add(&mut self, list: List, item: &str) -> bool {
        let item = item.split_whitespace().collect::<Vec<_>>().join(" ");
        let v = self.items_mut(list);
        if item.is_empty() || v.len() >= MAX_ITEMS || v.iter().any(|x| x.to_lowercase() == item.to_lowercase()) {
            return false;
        }
        v.push(item);
        true
    }

    /// Takes off the item named, or the only one with those words in it. What was taken off.
    pub fn remove(&mut self, list: List, item: &str) -> Option<String> {
        let w = item.trim().to_lowercase();
        let v = self.items_mut(list);
        let i = v.iter().position(|x| x.to_lowercase() == w).or_else(|| {
            let hits: Vec<usize> = (0..v.len()).filter(|&i| v[i].to_lowercase().contains(&w)).collect();
            (hits.len() == 1).then(|| hits[0])
        })?;
        Some(v.remove(i))
    }

    pub fn remove_at(&mut self, list: List, i: usize) -> Option<String> {
        let v = self.items_mut(list);
        (i < v.len()).then(|| v.remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_remove_and_round_trip() {
        let mut l = Lists::default();
        assert!(l.add(List::Shopping, "นม"));
        assert!(l.add(List::Shopping, " fresh  eggs "));
        assert!(!l.add(List::Shopping, "นม"), "already there");
        assert!(!l.add(List::Shopping, "Fresh eggs"), "the same, another case");
        assert!(l.add(List::Todo, "send the report"));
        let text = l.render();
        assert_eq!(text, "# lists v1\nbuy นม\nbuy fresh eggs\ndo send the report\n");
        let mut back = Lists::parse(&text);
        assert_eq!(back, l);
        assert_eq!(back.remove(List::Shopping, "eggs").as_deref(), Some("fresh eggs"), "the only one with that word");
        assert_eq!(back.remove(List::Shopping, "bread"), None);
        assert_eq!(back.remove(List::Todo, "Send the report").as_deref(), Some("send the report"));
        assert_eq!(back.items(List::Shopping), ["นม"]);
    }
}
