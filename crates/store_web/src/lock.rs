//! The browser's Web Locks: how tabs agree on which one writes a database.
//!
//! Owns: `Lock`, `hold`. Not allowed: knowledge of what the lock protects.
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};

#[wasm_bindgen]
extern "C" {
    type LockManager;
    #[wasm_bindgen(method, catch)]
    fn request(
        this: &LockManager,
        name: &str,
        callback: &js_sys::Function,
    ) -> Result<js_sys::Promise, JsValue>;
}

fn manager() -> Option<LockManager> {
    let navigator = web_sys::window()?.navigator();
    let locks = js_sys::Reflect::get(navigator.as_ref(), &JsValue::from_str("locks")).ok()?;
    (!locks.is_undefined() && !locks.is_null()).then(|| locks.unchecked_into())
}

/// A wanted or held lock. `release` gives it up (or withdraws the wish as soon as it is granted);
/// closing the tab releases it too.
#[derive(Default)]
pub struct Lock {
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// Resolves the promise that keeps the lock.
    let_go: Option<js_sys::Function>,
    released: bool,
}

impl Lock {
    pub fn release(&self) {
        let mut state = self.state.borrow_mut();
        state.released = true;
        if let Some(let_go) = state.let_go.take() {
            let _ = let_go.call0(&JsValue::NULL);
        }
    }
}

/// Ask for `name` and keep it once granted, now or when its holder lets go; `granted` runs then.
/// Without Web Locks (an insecure page) it is granted at once.
pub fn hold(name: &str, granted: impl FnOnce() + 'static) -> Lock {
    let lock = Lock::default();
    let Some(manager) = manager() else {
        granted();
        return lock;
    };
    let state = lock.state.clone();
    let callback = Closure::once_into_js(move |_: JsValue| -> JsValue {
        if state.borrow().released {
            return JsValue::UNDEFINED;
        }
        // The lock is held until this promise resolves.
        let keep = js_sys::Promise::new(&mut |resolve, _| {
            state.borrow_mut().let_go = Some(resolve);
        });
        granted();
        keep.into()
    });
    if manager.request(name, callback.unchecked_ref()).is_err() {
        web_sys::console::error_1(&JsValue::from_str("local store: the lock was refused"));
    }
    lock
}
