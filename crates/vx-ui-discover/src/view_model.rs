use crate::{
    append_page, filter_compatible, source_name, Filters, Instance, ResultItem, SearchResults,
};

/// UI-thread state for the Discover screen. The Slint page mirrors these values and emits intents.
#[derive(Clone, Debug, Default)]
pub struct DiscoverViewModel {
    pub filters: Filters,
    pub instance_name: String,
    pub results: SearchResults,
    pub result_state: ResultState,
    /// Display name of the source that could not be reached, for the Error state ("CurseForge").
    pub error_source: String,
    pub installing_id: Option<String>,
    pub install_error: Option<String>,
    /// Index (among the visible cards) of the first card of the newest page. The page's cards stagger in from
    /// here; cards before it were already on screen. 0 after any search or filter change.
    pub wave_start: usize,
}

/// True when the server has another page for the current list. Horizon has no paging (its search ignores
/// the page), so it never has one. Needs no instance: browsing without one pages the same way.
pub fn more_pages(filters: &Filters, results: &SearchResults, state: &ResultState) -> bool {
    !filters.horizon() && results.has_more && *state == ResultState::Ready
}

/// Whether "Load more" may ask for the next page now: there is one, and no page is already loading.
pub fn can_load_more(
    filters: &Filters,
    results: &SearchResults,
    state: &ResultState,
    loading_more: bool,
) -> bool {
    !loading_more && more_pages(filters, results, state)
}

/// "Showing 15 of 45" for the cards on screen. `total` never reads below the shown count, and an empty list
/// has no line.
pub fn results_summary(shown: usize, total: usize) -> String {
    if shown == 0 {
        return String::new();
    }
    format!("Showing {shown} of {}", total.max(shown))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ResultState {
    #[default]
    Loading,
    Ready,
    Empty,
    Error,
    NoHorizonInstance,
}

impl DiscoverViewModel {
    pub fn select_instance(&mut self, instance: &Instance) {
        self.instance_name = instance.name.clone();
        self.filters.set_instance(instance);
        self.results = SearchResults::default();
        self.wave_start = 0;
        self.result_state = if self.filters.horizon() && self.filters.instance_id.is_empty() {
            ResultState::NoHorizonInstance
        } else {
            ResultState::Loading
        };
    }

    pub fn update_filter(&mut self, key: &str, value: &str) {
        match key {
            "query" => self.filters.query = value.to_string(),
            "kind" => self.filters.kind = value.to_string(),
            "source" => self.filters.source = value.to_string(),
            "loader" => self.filters.loader = value.to_string(),
            "mc_version" => self.filters.mc_version = value.to_string(),
            "version" => self.filters.version_id = value.to_string(),
            "category" => self.filters.category = value.to_string(),
            "sort" => self.filters.sort = value.to_string(),
            "show_incompatible" => self.filters.show_incompatible = value == "true",
            _ => return,
        }
        if key != "version" {
            // a picked build belongs to the list it came from; a new filter means a new list
            self.filters.version_id.clear();
        }
        self.filters.page = 0;
        self.results = SearchResults::default();
        self.wave_start = 0;
        self.result_state = ResultState::Loading;
    }

    pub fn apply_search(&mut self, result: Result<SearchResults, impl std::fmt::Display>) {
        match result {
            Ok(results) => self.accept(results),
            Err(_) => self.mark_unreachable(),
        }
    }

    pub fn apply_next_page(&mut self, result: Result<SearchResults, impl std::fmt::Display>) {
        match result {
            Ok(next) => {
                let before = self.visible_results().len();
                append_page(&mut self.results, next);
                if self.results.items.is_empty() {
                    self.accept(self.results.clone());
                } else {
                    self.wave_start = before;
                    self.result_state = ResultState::Ready;
                }
            }
            Err(_) => {
                // The cards already on screen stay, and the page that failed is given back so
                // "Load more" asks for the same page again.
                self.filters.page = self.filters.page.saturating_sub(1);
                self.result_state = ResultState::Ready;
            }
        }
    }

    /// Settles the page state for one answer. Nothing found with a failed source is an error,
    /// not an empty result: the user should see "Couldn't reach" and get a Retry.
    fn accept(&mut self, results: SearchResults) {
        let failed = results.failed_sources.clone();
        let has_items = !results.items.is_empty();
        self.results = results;
        self.wave_start = 0;
        if has_items {
            self.result_state = ResultState::Ready;
        } else if failed.is_empty() {
            self.result_state = ResultState::Empty;
        } else {
            self.error_source = failed
                .iter()
                .map(|id| source_name(id))
                .collect::<Vec<_>>()
                .join(" or ");
            self.result_state = ResultState::Error;
        }
    }

    /// The request itself failed (no answer at all). Names the source the filters asked for.
    pub fn mark_unreachable(&mut self) {
        self.results = SearchResults::default();
        self.error_source = source_name(&self.filters.source);
        self.result_state = ResultState::Error;
    }

    pub fn visible_results(&self) -> Vec<ResultItem> {
        filter_compatible(&self.results.items, self.filters.show_incompatible)
    }

    pub fn begin_install(&mut self, id: &str) {
        self.installing_id = Some(id.to_string());
        self.install_error = None;
    }

    /// Ends an install that waits for a confirmation: the card goes back to idle with no error.
    pub fn cancel_install(&mut self, id: &str) {
        self.review_pending(id);
    }

    /// The install of `id` now waits for the person's answer in the review dialog: it stops showing as installing,
    /// with no error.
    pub fn review_pending(&mut self, id: &str) {
        if self.installing_id.as_deref() == Some(id) {
            self.installing_id = None;
        }
    }

    pub fn finish_install(&mut self, id: &str, success: bool, message: Option<String>) {
        if self.installing_id.as_deref() != Some(id) {
            return;
        }
        self.installing_id = None;
        if success {
            if let Some(item) = self.results.items.iter_mut().find(|item| item.id == id) {
                item.installed = true;
            }
            self.install_error = None;
        } else {
            self.install_error =
                Some(message.unwrap_or_else(|| "Install failed. Try again.".into()));
        }
    }

    pub fn next_page_call(&mut self) -> Option<(&'static str, Vec<serde_json::Value>)> {
        crate::advance_page(&mut self.filters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ResultItem;

    #[test]
    fn filter_updates_reset_paging_and_result_state() {
        let mut vm = DiscoverViewModel::default();
        vm.filters.page = 4;
        vm.update_filter("query", "sodium");
        assert_eq!(vm.filters.query, "sodium");
        assert_eq!(vm.filters.page, 0);
        assert_eq!(vm.result_state, ResultState::Loading);
    }

    #[test]
    fn search_and_install_states_update_the_view_model() {
        let mut vm = DiscoverViewModel::default();
        vm.apply_search(Ok::<_, String>(SearchResults::default()));
        assert_eq!(vm.result_state, ResultState::Empty);
        vm.results.items.push(ResultItem {
            id: "p1".into(),
            ..Default::default()
        });
        vm.begin_install("p1");
        vm.finish_install("p1", true, None);
        assert_eq!(vm.installing_id, None);
        assert!(vm.results.items[0].installed);
    }
    fn one_page(ids: &[&str], has_more: bool, total: usize) -> SearchResults {
        SearchResults {
            items: ids
                .iter()
                .map(|id| ResultItem {
                    id: (*id).into(),
                    compatible: Some(true),
                    ..Default::default()
                })
                .collect(),
            has_more,
            total,
            ..Default::default()
        }
    }

    #[test]
    fn load_more_is_allowed_without_an_instance() {
        // Browsing with no instance chosen: no install target, but the list still pages.
        let mut vm = DiscoverViewModel::default();
        assert!(vm.filters.instance_id.is_empty());
        vm.apply_search(Ok::<_, String>(one_page(&["a", "b"], true, 45)));
        assert_eq!(vm.result_state, ResultState::Ready);
        assert!(can_load_more(
            &vm.filters,
            &vm.results,
            &vm.result_state,
            false
        ));
    }

    #[test]
    fn load_more_follows_has_more_and_refuses_while_loading() {
        let filters = Filters::default();
        let ready = ResultState::Ready;
        let more = one_page(&["a"], true, 45);
        let last = one_page(&["a"], false, 1);
        assert!(can_load_more(&filters, &more, &ready, false));
        assert!(!can_load_more(&filters, &more, &ready, true));
        assert!(!can_load_more(&filters, &last, &ready, false));
        // Only a Ready list pages: loading, empty and error states show no Load more.
        assert!(!can_load_more(
            &filters,
            &more,
            &ResultState::Loading,
            false
        ));
        assert!(!can_load_more(&filters, &more, &ResultState::Error, false));
    }

    #[test]
    fn horizon_has_no_paging() {
        let horizon = Filters {
            loader: "horizon".into(),
            kind: "horizon_mod".into(),
            ..Filters::default()
        };
        let more = one_page(&["a"], true, 45);
        assert!(!more_pages(&horizon, &more, &ResultState::Ready));
        assert!(!can_load_more(&horizon, &more, &ResultState::Ready, false));
    }

    #[test]
    fn showing_line_counts_shown_of_total() {
        assert_eq!(results_summary(15, 45), "Showing 15 of 45");
        assert_eq!(results_summary(30, 30), "Showing 30 of 30");
        // A total below the shown count never reads backwards.
        assert_eq!(results_summary(20, 12), "Showing 20 of 20");
        // No cards, no line.
        assert_eq!(results_summary(0, 45), "");
    }

    #[test]
    fn next_page_appends_and_starts_a_wave_at_the_old_end() {
        let mut vm = DiscoverViewModel::default();
        vm.apply_search(Ok::<_, String>(one_page(&["a", "b", "c"], true, 9)));
        assert_eq!(vm.wave_start, 0);
        vm.apply_next_page(Ok::<_, String>(one_page(&["d", "e"], true, 9)));
        assert_eq!(vm.results.items.len(), 5);
        assert_eq!(vm.wave_start, 3);
        assert_eq!(vm.result_state, ResultState::Ready);
        // A new search starts a fresh wave from the first card.
        vm.update_filter("query", "sodium");
        assert_eq!(vm.wave_start, 0);
    }

    #[test]
    fn a_failed_next_page_keeps_the_cards_and_gives_the_page_back() {
        let mut vm = DiscoverViewModel::default();
        vm.apply_search(Ok::<_, String>(one_page(&["a", "b"], true, 45)));
        vm.filters.page = 1;
        vm.apply_next_page(Err::<SearchResults, _>("offline"));
        assert_eq!(vm.result_state, ResultState::Ready);
        assert_eq!(vm.results.items.len(), 2);
        assert_eq!(vm.filters.page, 0);
        assert!(can_load_more(
            &vm.filters,
            &vm.results,
            &vm.result_state,
            false
        ));
    }
}
