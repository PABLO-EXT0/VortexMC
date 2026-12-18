//! The installed-list search: which rows match the search text (case-insensitive substring of the name).

use crate::ContentItem;

/// The rows whose name matches `query`, in their order.
pub fn filtered_items<'a>(items: &'a [ContentItem], query: &str) -> Vec<&'a ContentItem> {
    items
        .iter()
        .filter(|item| matches_query(&item.name, query))
        .collect()
}

/// Whether a row's name matches the search text. An empty search matches every row.
pub fn matches_query(name: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || name.to_lowercase().contains(&query)
}

#[cfg(test)]
mod tests {
    use super::matches_query;

    #[test]
    fn search_matches_names_without_case_and_empty_matches_all() {
        assert!(matches_query("Terrain Tools", ""));
        assert!(matches_query("Terrain Tools", "   "));
        assert!(matches_query("Terrain Tools", "terrain"));
        assert!(matches_query("Terrain Tools", " TOOLS "));
        assert!(matches_query("Light Meter", "meter"));
        assert!(!matches_query("Light Meter", "shader"));
    }
}
