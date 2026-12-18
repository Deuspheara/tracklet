//! The few IndexedDB calls the store needs, as futures. One object store of byte values under
//! string keys.
//!
//! Owns: `open`, `open_version`, `read`, `read_all`, `update`, `done`, `delete`. Not allowed: knowledge of what the keys mean.
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    IdbDatabase, IdbObjectStore, IdbOpenDbRequest, IdbRequest, IdbTransaction, IdbTransactionMode,
};

pub const KV: &str = "kv";

pub fn err(e: JsValue) -> String {
    e.dyn_ref::<web_sys::DomException>()
        .map(|d| d.message())
        .or_else(|| e.as_string())
        .unwrap_or_else(|| "IndexedDB request failed".into())
}

fn factory() -> Result<web_sys::IdbFactory, String> {
    web_sys::window()
        .ok_or("no window")?
        .indexed_db()
        .map_err(err)?
        .ok_or_else(|| "IndexedDB is not available".into())
}

/// The result of `request`, once it succeeds.
async fn wait(request: &IdbRequest) -> Result<JsValue, String> {
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
    });
    JsFuture::from(promise)
        .await
        .map_err(|_| "IndexedDB request failed".to_string())?;
    request.result().map_err(err)
}

/// Resolves once `tx` is durably committed.
pub async fn done(tx: &IdbTransaction) -> Result<(), String> {
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        tx.set_oncomplete(Some(&resolve));
        tx.set_onerror(Some(&reject));
        tx.set_onabort(Some(&reject));
    });
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|_| "IndexedDB transaction failed".to_string())
}

/// Open `name` at whatever version it has, creating it if needed.
pub async fn open(name: &str) -> Result<IdbDatabase, String> {
    opened(factory()?.open(name).map_err(err)?).await
}

/// Open `name` as `version`: if that is newer, every other connection is told to close first.
pub async fn open_version(name: &str, version: f64) -> Result<IdbDatabase, String> {
    opened(factory()?.open_with_f64(name, version).map_err(err)?).await
}

async fn opened(request: IdbOpenDbRequest) -> Result<IdbDatabase, String> {
    let upgrading = request.clone();
    let upgrade = Closure::once_into_js(move |_: web_sys::Event| {
        if let Ok(db) = upgrading.result() {
            let _ = db.unchecked_into::<IdbDatabase>().create_object_store(KV);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let db: IdbDatabase = wait(&request).await?.unchecked_into();
    // Another tab deleting the database (signing out) or opening a newer version waits until every connection closes.
    let closing = db.clone();
    let close = Closure::once_into_js(move |_: web_sys::Event| closing.close());
    db.set_onversionchange(Some(close.unchecked_ref()));
    Ok(db)
}

/// The `(key, value)` of those of `keys` that exist.
pub async fn read(db: &IdbDatabase, keys: &[&str]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let tx = db
        .transaction_with_str_and_mode(KV, IdbTransactionMode::Readonly)
        .map_err(err)?;
    let store = tx.object_store(KV).map_err(err)?;
    let requests: Vec<_> = keys
        .iter()
        .map(|k| store.get(&JsValue::from_str(k)).map_err(err))
        .collect::<Result<_, _>>()?;
    // Every listener is attached before the first await: no event can be missed.
    let values = futures::future::join_all(requests.iter().map(wait)).await;
    let mut out = vec![];
    for (key, value) in keys.iter().zip(values) {
        let value = value?;
        if !value.is_undefined() {
            out.push((key.to_string(), js_sys::Uint8Array::new(&value).to_vec()));
        }
    }
    Ok(out)
}

/// Every `(key, value)` of the store, in key order.
pub async fn read_all(db: &IdbDatabase) -> Result<Vec<(String, Vec<u8>)>, String> {
    let tx = db
        .transaction_with_str_and_mode(KV, IdbTransactionMode::Readonly)
        .map_err(err)?;
    let store = tx.object_store(KV).map_err(err)?;
    let (keys, values) = (
        store.get_all_keys().map_err(err)?,
        store.get_all().map_err(err)?,
    );
    // Both listeners are attached before the first await: neither event can be missed.
    let (keys, values) = futures::future::join(wait(&keys), wait(&values)).await;
    Ok(entries(&keys?, &values?))
}

fn entries(keys: &JsValue, values: &JsValue) -> Vec<(String, Vec<u8>)> {
    let (keys, values) = (js_sys::Array::from(keys), js_sys::Array::from(values));
    keys.iter()
        .zip(values.iter())
        .filter_map(|(k, v)| Some((k.as_string()?, js_sys::Uint8Array::new(&v).to_vec())))
        .collect()
}

/// Read every entry and let `write` change the store in the same transaction, so nothing is
/// written in between. `write` runs inside the read's callback: a transaction does not outlive an
/// await.
pub async fn update<T: 'static>(
    db: &IdbDatabase,
    write: impl FnOnce(&IdbObjectStore, Vec<(String, Vec<u8>)>) -> Result<T, String> + 'static,
) -> Result<T, String> {
    let tx = db
        .transaction_with_str_and_mode(KV, IdbTransactionMode::Readwrite)
        .map_err(err)?;
    let store = tx.object_store(KV).map_err(err)?;
    let (keys, values) = (
        store.get_all_keys().map_err(err)?,
        store.get_all().map_err(err)?,
    );
    let written = Rc::new(RefCell::new(None));
    let (report, abort, read) = (written.clone(), tx.clone(), values.clone());
    // Requests succeed in the order they were made: the keys are there too.
    let then = Closure::once_into_js(move |_: web_sys::Event| {
        let result = (|| {
            let entries = entries(&keys.result().map_err(err)?, &read.result().map_err(err)?);
            write(&store, entries)
        })();
        if result.is_err() {
            let _ = abort.abort();
        }
        *report.borrow_mut() = Some(result);
    });
    values.set_onsuccess(Some(then.unchecked_ref()));
    let committed = done(&tx).await;
    match written.take() {
        Some(Err(e)) => Err(e),
        result => {
            committed?;
            result.unwrap_or_else(|| Err("IndexedDB read failed".into()))
        }
    }
}

pub async fn delete(name: &str) -> Result<(), String> {
    let request = factory()?.delete_database(name).map_err(err)?;
    wait(&request).await.map(|_| ())
}
