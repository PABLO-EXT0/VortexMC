//! A fake github.com: nothing here ever leaves the machine.
#![allow(dead_code)]
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use vx_home::fetch::{Fetcher, Reply, Transport};

pub type Route = Box<dyn Fn(&str) -> Result<(u16, String, Vec<u8>), String> + Send + Sync>;

pub struct Site {
    pub hits: Mutex<Vec<String>>,
    pub route: Mutex<Route>,
}

pub struct Fake(pub Arc<Site>);

impl Site {
    pub fn new(route: Route) -> Arc<Site> {
        Arc::new(Site {
            hits: Mutex::new(vec![]),
            route: Mutex::new(route),
        })
    }
    pub fn hits(&self) -> Vec<String> {
        self.hits.lock().unwrap().clone()
    }
    pub fn set(&self, route: Route) {
        *self.route.lock().unwrap() = route;
    }
    pub fn fetcher(self: &Arc<Self>) -> Fetcher {
        Fetcher::new(Box::new(Fake(self.clone())))
    }
}

impl Transport for Fake {
    fn get(&self, url: &str) -> Result<Reply, String> {
        self.0.hits.lock().unwrap().push(url.to_string());
        let (status, location, body) = (self.0.route.lock().unwrap())(url)?;
        Ok(Reply {
            status,
            location,
            length: Some(body.len() as u64),
            body: Box::new(Cursor::new(body)),
        })
    }
}
