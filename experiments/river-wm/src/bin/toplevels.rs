//! Lists windows through ext_foreign_toplevel_list_v1, the way an external bar or switcher would.
//! Usage: toplevels [SECONDS]   (prints "toplevel app_id=... title=..." lines, then exits)
use std::time::{Duration, Instant};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child, globals::{GlobalListContents, registry_queue_init}, protocol::wl_registry};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self as handle, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self as list, ExtForeignToplevelListV1},
};

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(_: &mut Self, _: &ExtForeignToplevelListV1, _: list::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    event_created_child!(State, ExtForeignToplevelListV1, [list::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ())]);
}
impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(_: &mut Self, h: &ExtForeignToplevelHandleV1, e: handle::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            handle::Event::AppId { app_id } => println!("toplevel {:?} app_id={app_id}", h.id()),
            handle::Event::Title { title } => println!("toplevel {:?} title={title}", h.id()),
            handle::Event::Closed => println!("toplevel {:?} closed", h.id()),
            _ => {}
        }
    }
}

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let conn = Connection::connect_to_env().expect("no wayland display");
    let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("registry");
    let _list: ExtForeignToplevelListV1 = globals.bind(&queue.handle(), 1..=1, ()).expect("ext_foreign_toplevel_list_v1 missing");
    let mut state = State;
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        queue.roundtrip(&mut state).expect("roundtrip");
        std::thread::sleep(Duration::from_millis(100));
    }
}
