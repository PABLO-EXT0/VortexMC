use crate::{append_page, filter_compatible, Filters, Instance, ResultItem, SearchResults};

/// UI-thread state for the Discover screen. The Slint page mirrors these values and emits intents.
#[derive(Clone, Debug, Default)]
pub struct DiscoverViewModel {
    pub filters: Filters,
    pub instance_name: String,
    pub results: SearchResults,
    pub result_state: ResultState,
    pub installing_id: Option<String>,
    pub install_error: Option<String>,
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
            "category" => self.filters.category = value.to_string(),
            "sort" => self.filters.sort = value.to_string(),
            "show_incompatible" => self.filters.show_incompatible = value == "true",
            _ => return,
        }
        self.filters.page = 0;
        self.results = SearchResults::default();
        self.result_state = ResultState::Loading;
    }

    pub fn apply_search(&mut self, result: Result<SearchResults, impl std::fmt::Display>) {
        match result {
            Ok(results) => {
                self.result_state = if results.items.is_empty() {
                    ResultState::Empty
                } else {
                    ResultState::Ready
                };
                self.results = results;
            }
            Err(_) => {
                self.results = SearchResults::default();
                self.result_state = ResultState::Error;
            }
        }
    }

    pub fn apply_next_page(&mut self, result: Result<SearchResults, impl std::fmt::Display>) {
        match result {
            Ok(next) => {
                append_page(&mut self.results, next);
                self.result_state = if self.results.items.is_empty() {
                    ResultState::Empty
                } else {
                    ResultState::Ready
                };
            }
            Err(_) => self.result_state = ResultState::Error,
        }
    }

    pub fn visible_results(&self) -> Vec<ResultItem> {
        filter_compatible(&self.results.items, self.filters.show_incompatible)
    }

    pub fn begin_install(&mut self, id: &str) {
        self.installing_id = Some(id.to_string());
        self.install_error = None;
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
}
