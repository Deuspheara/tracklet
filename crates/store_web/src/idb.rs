//! The few IndexedDB calls the store needs, as futures. One object store of byte values under
//! string keys.
//!
//! Owns: `open`, `read_all`, `done`, `delete`. Not allowed: knowledge of what the keys mean.
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbRequest, IdbTransaction, IdbTransactionMode};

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

pub async fn open(name: &str) -> Result<IdbDatabase, String> {
    let request = factory()?.open_with_u32(name, 1).map_err(err)?;
    let upgrading = request.clone();
    let upgrade = Closure::once_into_js(move |_: web_sys::Event| {
        if let Ok(db) = upgrading.result() {
            let _ = db.unchecked_into::<IdbDatabase>().create_object_store(KV);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let db: IdbDatabase = wait(&request).await?.unchecked_into();
    // Another tab deleting the database (signing out) waits until every connection closes.
    let closing = db.clone();
    let close = Closure::once_into_js(move |_: web_sys::Event| closing.close());
    db.set_onversionchange(Some(close.unchecked_ref()));
    Ok(db)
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
    let (keys, values) = (js_sys::Array::from(&keys?), js_sys::Array::from(&values?));
    Ok(keys
        .iter()
        .zip(values.iter())
        .filter_map(|(k, v)| Some((k.as_string()?, js_sys::Uint8Array::new(&v).to_vec())))
        .collect())
}

pub async fn delete(name: &str) -> Result<(), String> {
    let request = factory()?.delete_database(name).map_err(err)?;
    wait(&request).await.map(|_| ())
}
