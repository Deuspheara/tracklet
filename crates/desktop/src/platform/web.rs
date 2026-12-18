//! The browser side of `platform`: files in `localStorage`, requests on the page's event loop,
//! IndexedDB, and the page address.
use futures::channel::oneshot;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use uuid::Uuid;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

/// The small text files the app keeps (session, preferences, window and list state), stored as
/// `localStorage` entries. Not for binary or large data.
pub mod fs {
    use std::io::{Error, ErrorKind, Result};
    use std::path::{Path, PathBuf};

    const PREFIX: &str = "tracklet:fs:";

    fn storage() -> Result<web_sys::Storage> {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or_else(|| Error::new(ErrorKind::Unsupported, "storage is not available"))
    }

    fn key(path: &Path) -> String {
        format!("{PREFIX}{}", path.display())
    }

    pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
        storage()?
            .get_item(&key(path.as_ref()))
            .ok()
            .flatten()
            .ok_or_else(|| ErrorKind::NotFound.into())
    }

    pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        read_to_string(path).map(String::into_bytes)
    }

    pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<()> {
        let text = std::str::from_utf8(contents.as_ref())
            .map_err(|_| Error::new(ErrorKind::InvalidData, "only text is kept in a browser"))?;
        storage()?
            .set_item(&key(path.as_ref()), text)
            .map_err(|_| Error::new(ErrorKind::StorageFull, "browser storage is full"))
    }

    /// Directories need no creating.
    pub fn create_dir_all(_: impl AsRef<Path>) -> Result<()> {
        Ok(())
    }

    pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
        storage()?
            .remove_item(&key(path.as_ref()))
            .map_err(|_| ErrorKind::Other.into())
    }

    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
        let text = read_to_string(from.as_ref())?;
        write(to, text)?;
        remove_file(from)
    }

    pub fn is_file(path: &Path) -> bool {
        read_to_string(path).is_ok()
    }

    /// The files directly inside `dir`.
    pub fn list(dir: &Path) -> Result<Vec<PathBuf>> {
        let storage = storage()?;
        let count = storage
            .length()
            .map_err(|_| Error::from(ErrorKind::Other))?;
        Ok((0..count)
            .filter_map(|i| storage.key(i).ok().flatten())
            .filter_map(|k| k.strip_prefix(PREFIX).map(PathBuf::from))
            .filter(|p| p.parent() == Some(dir))
            .collect())
    }
}

/// Where network requests run: the page's event loop.
#[derive(Clone, Copy, Default)]
pub struct Io;
pub type ApiRuntime = Io;

/// The result of a spawned task.
pub struct Task<T>(oneshot::Receiver<T>);

impl<T> Future for Task<T> {
    type Output = Result<T, oneshot::Canceled>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(cx)
    }
}

impl Io {
    /// Start `future` now; dropping the returned task does not stop it.
    pub fn spawn<F: Future + 'static>(&self, future: F) -> Task<F::Output> {
        let (tx, rx) = oneshot::channel();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tx.send(future.await);
        });
        Task(rx)
    }

    pub fn handle(&self) -> Io {
        *self
    }
}

pub fn api_runtime() -> &'static ApiRuntime {
    &Io
}

pub type Store = store_web::WebStore;
pub type StoreHandle = store_web::WebHandle;

/// Open the IndexedDB database named by `path`, leaving a marker file there so the databases of
/// this browser can be listed like the desktop's.
pub async fn open_store(path: &Path, workspace: Uuid) -> Result<Store, String> {
    let store = Store::open(&path.display().to_string(), workspace)
        .await
        .map_err(|e| e.to_string())?;
    fs::write(path, b"indexeddb").map_err(|e| e.to_string())?;
    Ok(store)
}

/// The server that served this page.
pub fn configured_server() -> Option<String> {
    web_sys::window()?.location().origin().ok()
}

/// The file system, for background tasks (same calls as `fs`).
pub mod async_fs {
    use std::path::Path;

    pub async fn read(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
        super::fs::read(path)
    }
    pub async fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
        super::fs::write(path, contents)
    }
    pub async fn create_dir_all(path: impl AsRef<Path>) -> std::io::Result<()> {
        super::fs::create_dir_all(path)
    }
}

/// Largest file read into memory from the file picker; larger ones come back without bytes.
const MAX_PICKED: f64 = 64. * 1024. * 1024.;

/// A file the user chose.
pub struct PickedFile {
    pub name: String,
    pub size: usize,
    pub bytes: Vec<u8>,
}

/// The files of a list, taken at once: a drop's list empties when its event ends.
fn files_of(list: &web_sys::FileList) -> Vec<web_sys::File> {
    (0..list.length()).filter_map(|i| list.get(i)).collect()
}

async fn read_picked(files: Vec<web_sys::File>) -> Vec<PickedFile> {
    let mut out = vec![];
    for file in files {
        let size = file.size();
        let bytes = if size > MAX_PICKED {
            vec![]
        } else {
            match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                Ok(buffer) => js_sys::Uint8Array::new(&buffer).to_vec(),
                Err(_) => continue,
            }
        };
        out.push(PickedFile {
            name: file.name(),
            size: size as usize,
            bytes,
        });
    }
    out
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

fn open_picker(accept: &str, multiple: bool, tx: oneshot::Sender<Vec<PickedFile>>) -> Option<()> {
    let input: web_sys::HtmlInputElement =
        document()?.create_element("input").ok()?.dyn_into().ok()?;
    input.set_type("file");
    input.set_accept(accept);
    input.set_multiple(multiple);
    let tx = Rc::new(RefCell::new(Some(tx)));
    let (chosen, answered) = (input.clone(), tx.clone());
    let change = Closure::once_into_js(move |_: web_sys::Event| {
        if let (Some(list), Some(tx)) = (chosen.files(), answered.borrow_mut().take()) {
            let files = files_of(&list);
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tx.send(read_picked(files).await);
            });
        }
    });
    let cancel = Closure::once_into_js(move |_: web_sys::Event| {
        if let Some(tx) = tx.borrow_mut().take() {
            let _ = tx.send(vec![]);
        }
    });
    input.set_onchange(Some(change.unchecked_ref()));
    let _ = input.add_event_listener_with_callback("cancel", cancel.unchecked_ref());
    input.click();
    Some(())
}

/// Show the browser's file picker. Call it while handling a click or a key: browsers refuse it
/// otherwise. Cancelling gives an empty list.
pub fn pick_files(accept: &str, multiple: bool) -> impl Future<Output = Vec<PickedFile>> + use<> {
    let (tx, rx) = oneshot::channel();
    let _ = open_picker(accept, multiple, tx);
    async move { rx.await.unwrap_or_default() }
}

/// Hand `bytes` to the browser as a download named `name`.
pub fn download(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let failed = |_: JsValue| "the browser refused the download".to_string();
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob =
        web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(failed)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(failed)?;
    let anchor: web_sys::HtmlAnchorElement = document()
        .and_then(|d| d.create_element("a").ok())
        .and_then(|a| a.dyn_into().ok())
        .ok_or("no document")?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    // The download reads the address after the click returns.
    let revoke = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    if let Some(window) = web_sys::window() {
        let _ = window
            .set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 60_000);
    }
    Ok(())
}

/// `<this page>#/`: what comes before the target in a link to the web app.
fn link_base() -> Option<String> {
    let location = web_sys::window()?.location();
    Some(format!(
        "{}{}#/",
        location.origin().ok()?,
        location.pathname().ok()?
    ))
}

/// The link to hand to someone for `tracklet://` link `link`: an address of this web app.
pub fn share_link(link: String) -> String {
    match (link.strip_prefix("tracklet://"), link_base()) {
        (Some(target), Some(base)) => format!("{base}{target}"),
        _ => link,
    }
}

/// `text` as typed or pasted by someone, in the `tracklet://` form the app reads.
pub fn incoming_link(text: &str) -> String {
    let trimmed = text.trim();
    match link_base().and_then(|base| trimmed.strip_prefix(&base).map(str::to_string)) {
        Some(target) => format!("tracklet://{target}"),
        None => text.to_string(),
    }
}

/// Take the link in the address bar (`#/issue/ENG-12`), if there is one, and clear it so a
/// reload does not open it again.
fn take_address_link() -> Option<String> {
    let window = web_sys::window()?;
    let location = window.location();
    let target = location.hash().ok()?.strip_prefix("#/")?.to_string();
    if let Ok(history) = window.history() {
        let page = location.pathname().ok()?;
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&page));
    }
    (!target.is_empty()).then(|| format!("tracklet://{target}"))
}

/// An invitation opened in this browser, kept for an hour until the app has asked about it:
/// signing in through the mail's link opens another tab and reloads this one.
const KEPT_INVITE: &str = "/kept/invite-link";
const KEPT_MS: f64 = 3_600_000.;

fn keep_invite(link: &str) {
    if link.starts_with("tracklet://invite/") {
        let _ = fs::write(KEPT_INVITE, format!("{} {link}", js_sys::Date::now()));
    }
}

fn kept_invite() -> Option<String> {
    let file = fs::read_to_string(KEPT_INVITE).ok()?;
    let (at, link) = file.split_once(' ')?;
    let fresh = js_sys::Date::now() - at.parse::<f64>().ok()? < KEPT_MS;
    fresh.then(|| link.to_string())
}

/// The kept invitation has been put in front of someone signed in.
pub fn forget_invite() {
    let _ = fs::remove_file(KEPT_INVITE);
}

/// Hand `open` the link the page was opened with, a kept invitation, and every later link typed
/// into the address bar.
pub fn watch_address(open: impl Fn(String) + 'static) {
    let first = take_address_link();
    if let Some(link) = &first {
        keep_invite(link);
    }
    let kept = kept_invite().filter(|k| first.as_ref() != Some(k));
    first.into_iter().chain(kept).for_each(&open);
    let changed = Closure::<dyn FnMut()>::new(move || {
        if let Some(link) = take_address_link() {
            keep_invite(&link);
            open(link);
        }
    });
    if let Some(window) = web_sys::window() {
        let _ =
            window.add_event_listener_with_callback("hashchange", changed.as_ref().unchecked_ref());
    }
    // Lives as long as the page.
    changed.forget();
}

/// Whether the person is looking at the page.
pub fn focused(_: &gpui::App) -> bool {
    document().is_some_and(|d| d.has_focus().unwrap_or(true))
}

/// Ask to show notifications. Browsers only ask while handling a click or a key.
pub fn ask_notification_permission() {
    if web_sys::Notification::permission() == web_sys::NotificationPermission::Default {
        let _ = web_sys::Notification::request_permission();
    }
}

/// Show a system notification, if the person allowed it.
pub fn notify(title: &str, body: &str) {
    if web_sys::Notification::permission() != web_sys::NotificationPermission::Granted {
        return;
    }
    let options = web_sys::NotificationOptions::new();
    options.set_body(body);
    let _ = web_sys::Notification::new_with_options(title, &options);
}

/// Whether the browser runs on a Mac (or an iPad with a keyboard): shortcuts are the Mac's.
pub fn is_mac() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .is_some_and(|agent| agent.contains("Mac"))
}

/// Hand `dropped` the files dropped on the page.
pub fn watch_drops(dropped: impl Fn(Vec<PickedFile>) + 'static) {
    let dropped = Rc::new(dropped);
    let drop = Closure::<dyn FnMut(web_sys::DragEvent)>::new(move |event: web_sys::DragEvent| {
        // Without this the browser opens the file instead of the app.
        event.prevent_default();
        let Some(list) = event.data_transfer().and_then(|d| d.files()) else {
            return;
        };
        let files = files_of(&list);
        if files.is_empty() {
            return;
        }
        let dropped = dropped.clone();
        wasm_bindgen_futures::spawn_local(async move { dropped(read_picked(files).await) });
    });
    if let Some(window) = web_sys::window() {
        let _ = window.add_event_listener_with_callback("drop", drop.as_ref().unchecked_ref());
    }
    // Lives as long as the page.
    drop.forget();
}

/// The browser's own menu on a right click, except where the app opens one. The engine cancels
/// every `contextmenu` event on its canvas, so one that no menu claimed is stopped on its way
/// there. A long press and the menu key stay the app's.
pub fn watch_right_click() {
    let Some(window) = web_sys::window() else {
        return;
    };
    // The pointer of the right button press being handled.
    let pressed = Rc::new(Cell::new(None));
    let armed = pressed.clone();
    let down =
        Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |event: web_sys::PointerEvent| {
            let right = event.button() == 2 && event.pointer_type() != "touch";
            armed.set(right.then(|| event.pointer_id()));
            if right {
                ui::reset_right_click();
            }
        });
    let menu = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |event: web_sys::MouseEvent| {
        let Some(pointer) = pressed.take() else {
            return;
        };
        if ui::right_click_claimed() {
            return;
        }
        event.stop_propagation();
        // The browser's menu swallows the release: give it to the app now.
        if event.buttons() & 2 != 0 {
            release_right_button(&event, pointer);
        }
    });
    // On the way down to the canvas (capture), so before the engine sees either.
    for (name, listener) in [
        ("pointerdown", down.as_ref()),
        ("contextmenu", menu.as_ref()),
    ] {
        let _ =
            window.add_event_listener_with_callback_and_bool(name, listener.unchecked_ref(), true);
    }
    // Live as long as the page.
    down.forget();
    menu.forget();
}

fn release_right_button(event: &web_sys::MouseEvent, pointer: i32) {
    let Some(target) = event.target() else {
        return;
    };
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_pointer_id(pointer);
    init.set_pointer_type("mouse");
    init.set_button(2);
    init.set_client_x(event.client_x());
    init.set_client_y(event.client_y());
    if let Ok(up) = web_sys::PointerEvent::new_with_event_init_dict("pointerup", &init) {
        let _ = target.dispatch_event(&up);
    }
}

/// `PUT bytes` to `url`, telling `progress` the fraction sent (`fetch` cannot), and answer the
/// HTTP status.
pub async fn put_with_progress(
    url: &str,
    content_type: &str,
    bytes: &[u8],
    progress: impl Fn(f32) + 'static,
) -> Result<u16, String> {
    let refused = |_: JsValue| "the browser refused the upload".to_string();
    let request = web_sys::XmlHttpRequest::new().map_err(refused)?;
    request.open("PUT", url).map_err(refused)?;
    request
        .set_request_header("content-type", content_type)
        .map_err(refused)?;
    request.set_timeout(600_000);
    let upload = request.upload().map_err(refused)?;
    let sent =
        Closure::<dyn FnMut(web_sys::ProgressEvent)>::new(move |event: web_sys::ProgressEvent| {
            if event.length_computable() && event.total() > 0. {
                progress((event.loaded() / event.total()) as f32);
            }
        });
    upload.set_onprogress(Some(sent.as_ref().unchecked_ref()));
    let ended = js_sys::Promise::new(&mut |resolve, _| request.set_onloadend(Some(&resolve)));
    request
        .send_with_opt_js_u8_array(Some(&js_sys::Uint8Array::from(bytes)))
        .map_err(refused)?;
    let _ = wasm_bindgen_futures::JsFuture::from(ended).await;
    upload.set_onprogress(None);
    match request.status() {
        Ok(status) if status != 0 => Ok(status),
        _ => Err("upload failed: no answer from the server".into()),
    }
}

/// The session token in a saved session file.
fn token_of(file: Option<String>) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(&file?).ok()?["token"]
        .as_str()
        .map(str::to_string)
}

/// Reload the page when another tab signs in or out: this tab's session is no longer the
/// browser's. A tab waiting for the code follows the one where the mail's link was opened.
pub fn watch_session() {
    let changed =
        Closure::<dyn FnMut(web_sys::StorageEvent)>::new(|event: web_sys::StorageEvent| {
            let session = event.key().is_some_and(|k| k.ends_with("/session.json"));
            if !session {
                return;
            }
            if token_of(event.old_value()) != token_of(event.new_value())
                && let Some(window) = web_sys::window()
            {
                let _ = window.location().reload();
            }
        });
    if let Some(window) = web_sys::window() {
        let _ =
            window.add_event_listener_with_callback("storage", changed.as_ref().unchecked_ref());
    }
    changed.forget();
}

/// Whether the pointer is a finger (phones and tablets).
pub fn touch_screen() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|q| q.matches())
}

/// The languages the user reads, preferred first, as the browser names them.
pub fn preferred_languages() -> Vec<String> {
    web_sys::window()
        .map(|w| w.navigator().languages())
        .map(|all| all.iter().filter_map(|l| l.as_string()).collect())
        .unwrap_or_default()
}

/// How far ahead of UTC (ms) the user's clock is at the instant `at` (ms).
pub fn utc_offset_ms(at: i64) -> i64 {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at as f64));
    // Minutes behind UTC, so the sign turns over.
    (-date.get_timezone_offset() * 60_000.) as i64
}
