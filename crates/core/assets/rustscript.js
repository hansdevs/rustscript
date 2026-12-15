(async () => {
  const script = document.currentScript;

  if (document.readyState === "loading") {
    await new Promise((resolve) => document.addEventListener("DOMContentLoaded", resolve));
  }

  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  const nodes = new Map([[0, document.body]]);
  const stylesheet = document.head.appendChild(document.createElement("style"));

  let next = 1;
  let wasm;
  let overlay;
  let emit;
  let tick;
  let visit = () => {};
  let pages = [];

  const clean = (path) => path.replace(/(.)\/+$/, "$1");
  const address = () => clean(location.pathname) + location.search;

  const fits = (pattern, path) => {
    const wanted = pattern.split("/");
    const given = path.split("/");

    return wanted.length === given.length && wanted.every((part, at) => part.startsWith("{") || part === given[at]);
  };

  const ticks = {
    frame: (run) => requestAnimationFrame(run),
    second: (run) => setTimeout(run, 1000),
  };

  const listen = (node, name) => {
    const wait = ticks[name];

    if (!wait) return nodes.get(node).addEventListener(name, (event) => send(node, name, event));

    const run = () => {
      if (!nodes.has(node)) return;

      tick(node, name);
      wait(run);
    };

    wait(run);
  };

  const text = (pointer, length) => decoder.decode(new Uint8Array(wasm.memory.buffer, pointer, length));

  const pass = (value) => {
    const bytes = encoder.encode(value);
    const pointer = wasm.rustscript_alloc(bytes.length);

    new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);

    return [pointer, bytes.length];
  };

  const keep = (node) => {
    nodes.set(next, node);
    return next++;
  };

  const assign = (node, name, value) => {
    if (name === "value" && "value" in node) {
      if (node.value !== value) node.value = value;
    } else if (name === "checked" && "checked" in node) {
      node.checked = true;
    } else {
      node.setAttribute(name, value);
    }
  };

  const unassign = (node, name) => {
    if (name === "value" && "value" in node) node.value = "";
    if (name === "checked" && "checked" in node) node.checked = false;

    node.removeAttribute(name);
  };

  const send = (node, name, event) => {
    if (name === "submit") event.preventDefault();

    const target = event.currentTarget;

    emit(node, name, String(target.value ?? ""), event.key ?? "", target.checked ? 1 : 0);
  };

  const report = (message) => {
    if (!message) return overlay?.remove();

    overlay ??= document.createElement("pre");
    overlay.textContent = message;
    overlay.style.cssText =
      "position:fixed;left:0;right:0;bottom:0;margin:0;padding:12px 16px;max-height:40vh;overflow:auto;" +
      "background:#1b0d0d;color:#ff8a80;border-top:1px solid #ff8a80;font:13px/1.5 ui-monospace,monospace;" +
      "white-space:pre-wrap;z-index:2147483647";

    document.documentElement.appendChild(overlay);
    console.error(message);
  };

  const imports = {
    rustscript: {
      create_element: (pointer, length) => keep(document.createElement(text(pointer, length))),
      create_text: (pointer, length) => keep(document.createTextNode(text(pointer, length))),
      set_text: (node, pointer, length) => (nodes.get(node).data = text(pointer, length)),
      set_attribute: (node, name, nameLength, value, valueLength) =>
        assign(nodes.get(node), text(name, nameLength), text(value, valueLength)),
      remove_attribute: (node, pointer, length) => unassign(nodes.get(node), text(pointer, length)),
      append: (parent, child) => nodes.get(parent).appendChild(nodes.get(child)),
      insert_before: (parent, child, before) => nodes.get(parent).insertBefore(nodes.get(child), nodes.get(before)),
      remove: (node) => {
        nodes.get(node).remove();
        nodes.delete(node);
      },
      forget: (node) => nodes.delete(node),
      listen: (node, pointer, length) => listen(node, text(pointer, length)),
      set_stylesheet: (pointer, length) => (stylesheet.textContent = text(pointer, length)),
      set_title: (pointer, length) => (document.title = text(pointer, length)),
      print: (pointer, length) => console.log(text(pointer, length)),
      report: (pointer, length) => report(text(pointer, length)),
      now: () => performance.now(),
      copy: (pointer, length) => navigator.clipboard?.writeText(text(pointer, length)).catch(() => {}),
      pages: (pointer, length) => (pages = text(pointer, length).split("\n")),
    },
  };

  const load = async (url) => {
    const response = await fetch(url, { cache: "no-store" });

    if (response.ok) wasm.rustscript_load(...pass(await response.text()));
  };

  addEventListener("click", (event) => {
    const link = event.target.closest?.("a[href]");
    const plain = !event.defaultPrevented && !event.button && !event.metaKey && !event.ctrlKey && !event.shiftKey;

    if (!link || !plain || link.target || link.origin !== location.origin) return;
    const known = pages.some((pattern) => fits(pattern, clean(link.pathname)));
    const here = link.pathname + link.search === location.pathname + location.search;

    if (!known || here) return;

    event.preventDefault();
    history.pushState(null, "", link.href);
    visit(address());
    scrollTo(0, 0);
  });

  addEventListener("popstate", () => visit(address()));

  const { app, bundle, live, server } = script.dataset;

  if (server) {
    let session;
    let queue = Promise.resolve();

    const apply = {
      session: (id) => (session = id),
      pages: (paths) => (pages = paths.split("\n")),
      element: (id, tag) => nodes.set(id, document.createElement(tag)),
      text: (id, value) => nodes.set(id, document.createTextNode(value)),
      set_text: (id, value) => (nodes.get(id).data = value),
      set_attribute: (id, name, value) => assign(nodes.get(id), name, value),
      remove_attribute: (id, name) => unassign(nodes.get(id), name),
      append: (parent, child) => nodes.get(parent).appendChild(nodes.get(child)),
      insert_before: (parent, child, before) => nodes.get(parent).insertBefore(nodes.get(child), nodes.get(before)),
      remove: (id) => {
        nodes.get(id).remove();
        nodes.delete(id);
      },
      forget: (id) => nodes.delete(id),
      listen,
      stylesheet: (css) => (stylesheet.textContent = css),
      title: (title) => (document.title = title),
      copy: (value) => navigator.clipboard?.writeText(value).catch(() => {}),
      report,
    };

    const ask = async (path, body) => {
      const response = await fetch(`${server}/${path}`, { method: "POST", body });

      if (response.status === 410) return location.reload();
      if (!response.ok) return report(await response.text());

      for (const [name, ...parts] of await response.json()) apply[name](...parts);
    };

    const call = (path, body) =>
      (queue = queue.then(() => ask(path, body)).catch(() => report("The server cannot be reached.")));

    let waiting = 0;

    const mark = (element, busy) => element.toggleAttribute("data-busy", busy);

    emit = (node, name, value, key, checked) => {
      const sender = nodes.get(node);

      mark(sender, true);
      mark(document.body, ++waiting > 0);

      call("event", [session, node, name, key, checked, value].join("\n")).then(() => {
        mark(sender, false);
        mark(document.body, --waiting > 0);
      });
    };

    addEventListener("pagehide", () => navigator.sendBeacon(`${server}/leave`, session));

    let ticking = false;

    tick = (node, name) => {
      if (ticking) return;

      ticking = true;
      call("event", [session, node, name, "", 0, ""].join("\n")).then(() => (ticking = false));
    };

    visit = (path) => emit(0, "visit", path, "", 0);

    return call("join", address());
  }

  emit = (node, name, value, key, checked) =>
    wasm.rustscript_dispatch(node, ...pass(name), ...pass(value), ...pass(key), checked);

  wasm = (await WebAssembly.instantiateStreaming(fetch(app), imports)).instance.exports;
  tick = (node, name) => emit(node, name, "", "", 0);
  visit = (path) => wasm.rustscript_navigate(...pass(path));

  visit(address());
  wasm.rustscript_start();

  if (bundle) await load(bundle);

  if (live) {
    const events = new EventSource(live);

    events.addEventListener("page", () => load(bundle));
    events.addEventListener("restart", () => location.reload());
  }
})();
