//! `AbortController` and `AbortSignal` globals.
//!
//! QuickJS ships neither, and libraries such as `@a2ui/web_core` need them to
//! cancel in-flight work. The implementation is plain JavaScript evaluated
//! once per context, before the sandbox freezes the builtin prototypes, so it
//! never writes to a frozen object. A global that already exists is left
//! alone.

use rquickjs::{Ctx, Result};

const SOURCE: &str = r#"
(function () {
  "use strict";
  if (typeof globalThis.AbortController === "function") return;

  const states = new WeakMap();

  function state(signal) {
    const s = states.get(signal);
    if (s === undefined) throw new TypeError("Illegal invocation");
    return s;
  }

  function makeSignal() {
    const signal = Object.create(AbortSignal.prototype);
    states.set(signal, {
      aborted: false,
      reason: undefined,
      listeners: [],
      onabort: null,
    });
    return signal;
  }

  function abortError() {
    return Object.assign(new Error("This operation was aborted"), { name: "AbortError" });
  }

  function fire(signal, s) {
    const event = { type: "abort", target: signal, currentTarget: signal };
    for (const entry of s.listeners.slice()) {
      const index = s.listeners.indexOf(entry);
      if (index === -1) continue;
      if (entry.once) s.listeners.splice(index, 1);
      const listener = entry.listener;
      if (typeof listener === "function") listener.call(signal, event);
      else listener.handleEvent(event);
    }
    if (typeof s.onabort === "function") s.onabort.call(signal, event);
  }

  function abortSignal(signal, reason) {
    const s = state(signal);
    if (s.aborted) return;
    s.aborted = true;
    s.reason = reason === undefined ? abortError() : reason;
    fire(signal, s);
  }

  class AbortSignal {
    constructor() {
      throw new TypeError("Illegal constructor");
    }
    get aborted() {
      return state(this).aborted;
    }
    get reason() {
      return state(this).reason;
    }
    get onabort() {
      return state(this).onabort;
    }
    set onabort(value) {
      state(this).onabort = typeof value === "function" ? value : null;
    }
    throwIfAborted() {
      const s = state(this);
      if (s.aborted) throw s.reason;
    }
    addEventListener(type, listener, options) {
      const s = state(this);
      if (type !== "abort" || listener === null || listener === undefined) return;
      if (s.listeners.some((entry) => entry.listener === listener)) return;
      s.listeners.push({ listener, once: !!(options && options.once) });
    }
    removeEventListener(type, listener) {
      const s = state(this);
      if (type !== "abort") return;
      const index = s.listeners.findIndex((entry) => entry.listener === listener);
      if (index !== -1) s.listeners.splice(index, 1);
    }
    dispatchEvent(_event) {
      return true;
    }
    static abort(reason) {
      const signal = makeSignal();
      abortSignal(signal, reason);
      return signal;
    }
  }

  class AbortController {
    constructor() {
      signals.set(this, makeSignal());
    }
    get signal() {
      return signals.get(this);
    }
    abort(reason) {
      abortSignal(signals.get(this), reason);
    }
  }
  const signals = new WeakMap();

  for (const [name, value] of [["AbortSignal", AbortSignal], ["AbortController", AbortController]]) {
    Object.defineProperty(globalThis, name, {
      value,
      writable: true,
      configurable: true,
      enumerable: false,
    });
  }
})();
"#;

pub(super) fn install(ctx: &Ctx<'_>) -> Result<()> {
    ctx.eval::<(), _>(SOURCE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rquickjs::{Context, Runtime};

    /// Installs the globals, then freezes the builtin prototypes the way the
    /// sandbox does, so a write to one of them would fail here too.
    fn check(before_install: &str, script: &str) -> bool {
        let runtime = Runtime::new().expect("runtime");
        let context = Context::full(&runtime).expect("context");
        context.with(|ctx| {
            ctx.eval::<(), _>(before_install).expect("setup");
            install(&ctx).expect("install");
            ctx.eval::<(), _>(
                "for (const p of [Object.prototype, Array.prototype, Function.prototype, \
                 String.prototype, Number.prototype]) Object.freeze(p);",
            )
            .expect("freeze");
            ctx.eval::<bool, _>(script).expect("script")
        })
    }

    #[test]
    fn both_globals_are_functions() {
        assert!(check(
            "",
            "typeof AbortController === 'function' && typeof AbortSignal === 'function'"
        ));
    }

    #[test]
    fn abort_fires_once_and_in_order() {
        assert!(check(
            "",
            r#"(() => {
              const c = new AbortController();
              const seen = [];
              c.signal.addEventListener("abort", () => seen.push("abort"), { once: true });
              c.signal.onabort = () => seen.push("onabort");
              c.abort();
              c.abort();
              return seen.join(",") === "abort,onabort"
                && c.signal.aborted === true
                && c.signal.reason.name === "AbortError";
            })()"#
        ));
    }

    #[test]
    fn static_abort_carries_its_reason() {
        assert!(check(
            "",
            r#"(() => {
              const r = { why: 1 };
              const s = AbortSignal.abort(r);
              let thrown;
              try { s.throwIfAborted(); } catch (e) { thrown = e; }
              return s.aborted === true && s.reason === r && thrown === r;
            })()"#
        ));
    }

    #[test]
    fn removed_listener_is_not_called() {
        assert!(check(
            "",
            r#"(() => {
              const c = new AbortController();
              let calls = 0;
              const f = () => { calls++; };
              c.signal.addEventListener("abort", f);
              c.signal.removeEventListener("abort", f);
              c.abort();
              return calls === 0;
            })()"#
        ));
    }

    #[test]
    fn signal_constructor_is_illegal() {
        assert!(check(
            "",
            r#"(() => {
              try { new AbortSignal(); } catch (e) { return e instanceof TypeError; }
              return false;
            })()"#
        ));
    }

    #[test]
    fn an_existing_global_wins() {
        assert!(check(
            "globalThis.AbortController = function Marker() {};",
            "AbortController.name === 'Marker'"
        ));
    }
}
