// Discover uses the desktop global and models. Only explicit searches leave the app.
use crate::{AppWindow, DiscoverResult, DiscoverState, LibraryState, HomeState, library::{self, Item}};
use serde::Deserialize;
use serde_json::{json,Value};
use slint::{ComponentHandle, Model, SharedString};
use std::cell::{Cell,RefCell};
use crate::{PanelsState,PanelLiveDownload,PanelStoppedGroup,Chrome};
thread_local! { static INSTALL: RefCell<Option<Value>> = const { RefCell::new(None) }; }

thread_local! {
    static QUEUE: RefCell<std::collections::VecDeque<Value>> = RefCell::new(std::collections::VecDeque::new());
}

fn show_queue(app:&AppWindow, active:Option<PanelLiveDownload>) {
    let mut rows:Vec<_> = active.into_iter().collect();
    QUEUE.with_borrow(|pending| for item in pending {
        rows.push(PanelLiveDownload {
            id:item["project"].as_str().unwrap_or_default().into(),
            title:item["title"].as_str().unwrap_or_default().into(),
            detail:format!("Queued · {}",item["instance"].as_str().unwrap_or_default()).into(),
            percent:"".into(),fraction:0.0
        });
    });
    app.global::<PanelsState>().set_live_downloads(crate::model(rows));
}

fn advance(app:&AppWindow) {
    let ui=app.global::<DiscoverState>();
    let next=QUEUE.with_borrow_mut(|q|q.pop_front());
    INSTALL.set(next.clone());
    if let Some(data)=next {
        let project=data["project"].as_str().unwrap_or_default();
        ui.set_installing_id(project.into());
        show_queue(app,Some(PanelLiveDownload{
            id:project.into(),title:data["title"].as_str().unwrap_or(project).into(),
            detail:"Awaiting confirmation".into(),percent:"".into(),fraction:0.0
        }));
        library::catalog_request(app,data,0);
    } else {
        ui.set_installing_id("".into());
        show_queue(app,None);
    }
}

fn clear_download(app:&AppWindow) {
    let panel=app.global::<PanelsState>();
    panel.set_live_downloads(crate::model(vec![]));
    panel.set_stopped_groups(crate::model(vec![]));
    panel.set_failed_count(0);
    panel.set_any_resumable(false);
    app.global::<Chrome>().set_download_progress(-1.);
}

fn retry(app:&AppWindow) {
    if app.global::<PanelsState>().get_stopped_groups().row_count()==0 {return;}
    if let Some(data)=INSTALL.with_borrow(Clone::clone) {
        clear_download(app);
        app.global::<DiscoverState>().set_install_error_id("".into());
        library::catalog_request(app,data,0);
    }
}

fn downloads(app:&AppWindow) {
    let panel=app.global::<PanelsState>();
    let weak=app.as_weak();
    panel.on_pause_all_downloads(move || if let Some(app)=weak.upgrade() {
        library::catalog_request(&app,json!({"op":"pauseCatalog"}),0);
    });
    let weak=app.as_weak();
    panel.on_resume_all_downloads(move || if let Some(app)=weak.upgrade() {retry(&app);});
    let weak=app.as_weak();
    panel.on_resume_download_group(move |_| if let Some(app)=weak.upgrade() {retry(&app);});
    let weak=app.as_weak();
    panel.on_retry_failed_downloads(move |_| if let Some(app)=weak.upgrade() {retry(&app);});
    let weak=app.as_weak();
    panel.on_dismiss_download_group(move |_| if let Some(app)=weak.upgrade() {
        if app.global::<PanelsState>().get_stopped_groups().row_count()==0 {return;}
        clear_download(&app);
        advance(&app);
        let ui=app.global::<DiscoverState>();
        ui.set_install_error_id("".into());
    });
}


thread_local! { static NEXT: Cell<usize> = const { Cell::new(0) }; static SERIAL: Cell<u32> = const { Cell::new(0) }; }

#[derive(Default,Deserialize)]
#[serde(default)]
pub struct Reply {
    pub next: usize, pub seq: u32, pub project: String, pub error: String, pub more: bool,
    pub detail: String, pub done:u64, pub total:u64, pub paused:bool,
    pub art: String, pub pixels: Vec<i32>,
    pub hits: Vec<Hit>, pub append: bool, pub cancelled: bool,
}
#[derive(Default,Deserialize)]
#[serde(default)]
pub struct Hit {
    id: String, title: String, author: String, category: String, updated: String,
    summary: String, downloads: String, count: String, can_install: bool, modpack: bool, installed: bool,
}

const CURATED_VERSIONS: &[&str] = &[
    "1.21.5", "1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1", "1.19.4", "1.19.2", "1.18.2",
    "1.16.5",
];

pub fn apply(app: &AppWindow, items: &[Item], preferred: &str) {
    let ui = app.global::<DiscoverState>();
    let packs = matches!(
        ui.get_content_value().as_str(),
        "Shaders" | "Resource packs" | "Data packs" | "Worlds"
    );
    let loader = ui.get_loader_value();
    let loader_matches = |i: &Item| {
        packs
            || i.loader.eq_ignore_ascii_case(loader.as_str())
            || (loader.eq_ignore_ascii_case("fabric") && i.loader.eq_ignore_ascii_case("quilt"))
            || (loader.eq_ignore_ascii_case("quilt") && i.loader.eq_ignore_ascii_case("fabric"))
            || (loader.eq_ignore_ascii_case("Horizon mods")
                && i.loader.eq_ignore_ascii_case("horizon"))
    };
    let mut version = ui.get_minecraft_value();
    if let Some(pref_item) = items
        .iter()
        .find(|i| !preferred.is_empty() && i.id == preferred)
    {
        if !pref_item.version.is_empty()
            && pref_item.version != version.as_str()
            && loader_matches(pref_item)
        {
            version = pref_item.version.clone().into();
            ui.set_minecraft_value(version.clone());
        }
    }
    let usable: Vec<_> = items
        .iter()
        .filter(|i| i.version == version.as_str() && loader_matches(i))
        .collect();
    let names: Vec<SharedString> = usable.iter().map(|i| {
        if usable.iter().filter(|other| other.name == i.name).count()>1 {
            format!("{} ({})",i.name,i.id).into()
        } else { i.name.clone().into() }
    }).collect();
    let selected = usable.iter().position(|i|i.id == preferred).or_else(|| (!usable.is_empty()).then_some(0));
    ui.set_instance_id(selected.map(|i|usable[i].id.clone().into()).unwrap_or_default());
    ui.set_instance_name(selected.map(|i|names[i].clone()).unwrap_or_default());
    ui.set_all_instances(crate::model(names.clone()));
    ui.set_instances(crate::model(names));
    ui.set_instance_ids(crate::model(usable.iter().map(|i|i.id.clone().into()).collect()));
}

fn command(app: &AppWindow, action: &str, project: &str, offset: usize) -> Value {
    let ui = app.global::<DiscoverState>();
    json!({"op":action,"project":project,"offset":offset,"id":ui.get_instance_id().as_str(),
        "instance":ui.get_instance_name().as_str(),"query":ui.get_search_text().as_str(),"content":ui.get_content_value().as_str(),
        "source":ui.get_source_value().as_str(),"version":ui.get_minecraft_value().as_str(),
        "loader":ui.get_loader_value().as_str(),"category":ui.get_category_value().as_str(),
        "sort":ui.get_sort_value().as_str(),"incompatible":ui.get_show_incompatible(),
        "installed":ui.get_installed_only()})
}

fn send(app: &AppWindow, mut data:Value) {
    let seq = SERIAL.with(|n| { n.set(n.get().wrapping_add(1)); n.get() });
    data["seq"] = json!(seq);
    library::catalog_request(app, data, seq);
}

pub fn deliver(app: &AppWindow, reply: Reply) {
    let ui = app.global::<DiscoverState>();
    if !reply.art.is_empty() {
        if reply.pixels.len() != 4096 {return;}
        let model = ui.get_results();
        let Some(index) = model.iter().position(|row|row.id==reply.art.as_str()) else {return};
        let Some(mut row) = model.row_data(index) else {return};
        let mut buffer=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(64,64);
        let mut rgb=[0u32;3];
        for (pixel, argb) in buffer.make_mut_slice().iter_mut().zip(reply.pixels) {
            let [a,r,g,b]=argb.to_be_bytes();
            *pixel=slint::Rgba8Pixel::new(r,g,b,a);
            for (sum,channel) in rgb.iter_mut().zip([r,g,b]) { *sum+=u32::from(channel); }
        }
        let [r,g,b]=rgb.map(|sum| (18+sum/10240) as u8);
        row.tint=slint::Color::from_rgb_u8(r,g,b);
        row.icon=slint::Image::from_rgba8(buffer);
        row.icon_large=row.icon.clone();
        model.set_row_data(index,row);
        return;
    }
    if !reply.project.is_empty() {
        let Some(request)=INSTALL.with_borrow(Clone::clone) else {return;};
        if request["project"].as_str()!=Some(reply.project.as_str()) {return;}
        let title=SharedString::from(request["title"].as_str().unwrap_or(&reply.project));
        let panel=app.global::<PanelsState>();
        if !reply.detail.is_empty() {
            let fraction=reply.done as f32 / reply.total.max(1) as f32;
            let percent=if reply.total==0 {String::new()} else {format!("{:.0}%",100.*fraction)};
            show_queue(app,Some(PanelLiveDownload{
                id:reply.project.into(),title,detail:reply.detail.into(),percent:percent.into(),fraction
            }));
            app.global::<Chrome>().set_download_progress(fraction);
            return;
        }
        clear_download(app);
        if reply.paused || !reply.error.is_empty() {
            let failed_count=i32::from(!reply.paused);
            panel.set_any_resumable(reply.paused);
            panel.set_failed_count(failed_count);
            panel.set_stopped_groups(crate::model(vec![PanelStoppedGroup{
                group:reply.project.clone().into(),title,resumable:reply.paused,failed_count,
                message:if reply.paused {"Paused · Resume restarts this download".into()} else {reply.error.clone().into()},
                failed_text:reply.error.clone().into(),
            }]));
            show_queue(app,None);
            if reply.paused {return;}
        } else {
            advance(app);
        }
        if reply.cancelled || request["id"].as_str()!=Some(ui.get_instance_id().as_str()) {return;}
        if !reply.error.is_empty() {
            ui.set_install_error_id(reply.project.into());
            ui.set_install_error_message(reply.error.into());
        } else {
            let mut rows: Vec<_> = ui.get_results().iter().collect();
            for row in &mut rows { if row.id == reply.project.as_str() {row.installed=true;} }
            ui.set_results(crate::model(rows));
        }
        return;
    }
    if !SERIAL.with(|n| n.get()==reply.seq) {return;}
    ui.set_loading_more(false);
    if !reply.error.is_empty() {
        ui.set_error_source(ui.get_source_value());
        ui.set_result_state("error".into());
        return;
    }
    let mut rows = if reply.append {ui.get_results().iter().collect::<Vec<_>>()} else {Vec::new()};
    ui.set_wave_start(rows.len() as i32);
    for hit in reply.hits {
        if rows.iter().any(|r|r.id == hit.id.as_str()) {continue;}
        rows.push(DiscoverResult {
            id:hit.id.into(),title:hit.title.into(),author:hit.author.into(),
            category:hit.category.into(),updated:hit.updated.into(),summary:hit.summary.into(),
            downloads:hit.downloads.into(),count:hit.count.into(),installed:hit.installed,
            compatible:hit.can_install,can_install:hit.can_install,modpack:hit.modpack,pack_version:"Latest compatible".into(),
            ..Default::default()
        });
    }
    ui.set_results_summary(format!("{} projects",rows.len()).into());
    ui.set_results(crate::model(rows));
    NEXT.with(|n| n.set(reply.next));
    ui.set_has_more(reply.more);
    ui.set_result_state("ready".into());
}

pub fn setup(app:&AppWindow) {
    downloads(app);
    let ui=app.global::<DiscoverState>();
    ui.set_minecraft_value("1.21.4".into());
    ui.set_versions(crate::model(
        CURATED_VERSIONS
            .iter()
            .map(|v| SharedString::from(*v))
            .collect(),
    ));
    let weak=app.as_weak();
    ui.on_search_request(move |query| {
        let Some(app)=weak.upgrade() else{return};
        let ui=app.global::<DiscoverState>();
        ui.set_search_text(query);
        ui.set_install_error_id("".into());
        let preferred=if ui.get_instance_id().is_empty(){app.global::<HomeState>().get_selected_id()}else{ui.get_instance_id()};
        library::catalog_instances(&app,preferred.as_str());
        ui.set_result_state("loading".into());
        ui.set_results(crate::model(vec![]));
        ui.set_has_more(false);
        send(&app,command(&app,"search","",0));
    });
    let weak=app.as_weak();
    ui.on_load_more_request(move || if let Some(app)=weak.upgrade() {
        let ui=app.global::<DiscoverState>();
        if ui.get_loading_more() {return;}
        ui.set_loading_more(true);
        send(&app,command(&app,"search","",NEXT.with(|n| n.get())));
    });
    let weak=app.as_weak();
    ui.on_instance_selected(move |name,_|if let Some(app)=weak.upgrade(){
        let ui=app.global::<DiscoverState>();
        if let Some(index)=ui.get_instances().iter().position(|n|n==name) {
            ui.set_instance_id(ui.get_instance_ids().row_data(index).unwrap_or_default());
        }
    });
    let weak=app.as_weak();
    ui.on_filter_changed(move |kind,_|if let Some(app)=weak.upgrade(){
        let ui=app.global::<DiscoverState>();
        if kind=="installed" { ui.invoke_search_request(ui.get_search_text()); }
    });
    let weak=app.as_weak();
    ui.on_project_page_request(move |id|if let Some(app)=weak.upgrade(){
        library::catalog_request(&app,command(&app,"project",id.as_str(),0),0);
    });
    let weak=app.as_weak();
    ui.on_install_request(move |id|if let Some(app)=weak.upgrade(){
        let ui=app.global::<DiscoverState>();
        if ui.get_instance_id().is_empty(){return;}
        let mut data=command(&app,"install",id.as_str(),0);
        if let Some(hit)=ui.get_results().iter().find(|r|r.id==id) { data["title"]=json!(hit.title.as_str()); }
        data["folder"]=json!(app.global::<LibraryState>().get_folder().as_str());
        let same=|item:&Value| item["project"]==data["project"] && item["id"]==data["id"] && item["folder"]==data["folder"];
        if INSTALL.with_borrow(|active| active.as_ref().is_some_and(&same)) ||
            QUEUE.with_borrow(|q|q.iter().any(&same)) {
            ui.set_install_error_id(id);
            ui.set_install_error_message("Already in Downloads".into());
            return;
        }
        ui.set_install_error_id("".into());
        QUEUE.with_borrow_mut(|q|q.push_back(data));
        if INSTALL.with_borrow(Option::is_none) { advance(&app); }
        else {
            let first=app.global::<PanelsState>().get_live_downloads().row_data(0)
                .filter(|_|app.global::<PanelsState>().get_stopped_groups().row_count()==0);
            show_queue(&app,first);
        }
    });
    let weak=app.as_weak();
    ui.on_create_instance_request(move || if let Some(app)=weak.upgrade(){
        app.global::<LibraryState>().set_create_open(true);
    });
}
