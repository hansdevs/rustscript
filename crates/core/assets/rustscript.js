(async () => {
  const script = document.currentScript;

  if (document.readyState === "loading") {
    await new Promise((resolve) => document.addEventListener("DOMContentLoaded", resolve));
  }

  const decoder = new TextDecoder();
  const encoder = new TextEncoder();
  const nodes = new Map([[0, document.body]]);
  const heard = new Map();
  const held = new Map();
  const claimed = new Set();
  const pictures = new Map();
  const sounds = new Map();
  const drawn = new WeakMap();
  const stale = new Set();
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

  const named = (key) => (key.length === 1 ? key.toLowerCase() : key);
  const typing = (target) => target.closest?.("input, textarea, select, [contenteditable]");

  const holding = (key) => {
    claimed.add(key);

    return [...held.values()].includes(key);
  };

  addEventListener("keydown", (event) => {
    const key = named(event.key ?? "");
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;

    held.set(event.code, key);

    if (claimed.has(key) && plain && !typing(event.target)) event.preventDefault();
  });

  addEventListener("keyup", (event) => held.delete(event.code));
  addEventListener("blur", () => held.clear());

  const ticks = {
    frame: { wait: (run) => requestAnimationFrame(run), longest: 0.1 },
    second: { wait: (run) => setTimeout(run, 1000), longest: Infinity },
  };

  const point = (target, event) => {
    if (event.clientX === undefined) return [0, 0];

    const box = target.getBoundingClientRect();
    const x = event.clientX - box.left - target.clientLeft;
    const y = event.clientY - box.top - target.clientTop;
    const scaled = target instanceof HTMLCanvasElement && target.clientWidth && target.clientHeight;

    return scaled ? [(x * target.width) / target.clientWidth, (y * target.height) / target.clientHeight] : [x, y];
  };

  const send = (node, name, event) => {
    if (name === "submit") event.preventDefault();

    const target = event.currentTarget;

    emit(node, name, String(target.value ?? ""), event.key ?? "", target.checked ? 1 : 0, ...point(target, event), 0);
  };

  const listen = (node, name) => {
    const stops = heard.get(node) ?? heard.set(node, new Map()).get(node);
    const pace = ticks[name];

    if (!pace) {
      const target = nodes.get(node);
      const handle = (event) => send(node, name, event);

      target.addEventListener(name, handle);

      return stops.set(name, () => target.removeEventListener(name, handle));
    }

    let running = true;
    let last;

    const run = (now = performance.now()) => {
      if (!running || !nodes.has(node)) return;

      const passed = last === undefined ? 0 : Math.min((now - last) / 1000, pace.longest);

      if (tick(node, name, passed) !== false) last = now;

      pace.wait(run);
    };

    stops.set(name, () => (running = false));
    pace.wait(run);
  };

  const unlisten = (node, name) => {
    heard.get(node)?.get(name)?.();
    heard.get(node)?.delete(name);
  };

  const discard = (node) => {
    nodes.delete(node);
    heard.delete(node);
  };

  const shapes = {
    rect: (pen, [x, y, width, height, colour]) => {
      pen.fillStyle = colour;
      pen.fillRect(x, y, width, height);
    },
    circle: (pen, [x, y, radius, colour]) => {
      pen.fillStyle = colour;
      pen.beginPath();
      pen.arc(x, y, Math.max(0, radius), 0, 2 * Math.PI);
      pen.fill();
    },
    line: (pen, [x, y, toX, toY, colour, width]) => {
      pen.strokeStyle = colour;
      pen.lineWidth = width;
      pen.beginPath();
      pen.moveTo(x, y);
      pen.lineTo(toX, toY);
      pen.stroke();
    },
    text: (pen, [x, y, colour, size, words]) => {
      pen.fillStyle = colour;
      pen.font = `${size}px ${getComputedStyle(pen.canvas).fontFamily}`;
      pen.fillText(words, x, y);
    },
    image: (pen, [number, ...place]) => {
      const image = pictures.get(Number(number));

      if (image?.complete && image.naturalWidth) pen.drawImage(image, ...place);
    },
  };

  const redraw = (canvas) => {
    const list = drawn.get(canvas);

    if (list === undefined) return;

    const pen = canvas.getContext("2d");

    pen.clearRect(0, 0, canvas.width, canvas.height);
    pen.textBaseline = "top";

    for (const line of list.split("\n")) {
      const [shape, ...details] = line.split("\t");

      shapes[shape]?.(pen, details);
    }
  };

  const settle = () => {
    stale.forEach(redraw);
    stale.clear();
  };

  const draw = (node, list) => {
    const canvas = nodes.get(node);

    drawn.set(canvas, list);

    if (!stale.size) queueMicrotask(settle);

    stale.add(canvas);
  };

  const picture = (number, source) => {
    const image = new Image();

    image.onload = () => document.querySelectorAll("canvas").forEach(redraw);
    image.src = source;
    pictures.set(number, image);
  };

  const play = (source) => {
    const sound = sounds.get(source) ?? sounds.set(source, new Audio(source)).get(source);

    sound
      .cloneNode()
      .play()
      .catch(() => {});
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
        discard(node);
      },
      forget: (node) => discard(node),
      listen: (node, pointer, length) => listen(node, text(pointer, length)),
      unlisten: (node, pointer, length) => unlisten(node, text(pointer, length)),
      load_image: (number, pointer, length) => picture(number, text(pointer, length)),
      draw: (node, pointer, length) => draw(node, text(pointer, length)),
      set_stylesheet: (pointer, length) => (stylesheet.textContent = text(pointer, length)),
      set_title: (pointer, length) => (document.title = text(pointer, length)),
      print: (pointer, length) => console.log(text(pointer, length)),
      report: (pointer, length) => report(text(pointer, length)),
      now: () => performance.now(),
      copy: (pointer, length) => navigator.clipboard?.writeText(text(pointer, length)).catch(() => {}),
      held: (pointer, length) => Number(holding(text(pointer, length))),
      random: () => Math.random(),
      play: (pointer, length) => play(text(pointer, length)),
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
        discard(id);
      },
      forget: (id) => discard(id),
      listen,
      unlisten,
      picture,
      draw,
      play,
      claim: (key) => claimed.add(key),
      stylesheet: (css) => (stylesheet.textContent = css),
      title: (title) => (document.title = title),
      copy: (value) => navigator.clipboard?.writeText(value).catch(() => {}),
      report,
    };

    const ask = async (path, body) => {
      const response = await fetch(`${server}/${path}`, { method: "POST", body, headers: { "x-rustscript": "1" } });

      if (response.status === 410) return location.reload();
      if (!response.ok) return report(await response.text());

      for (const [name, ...parts] of await response.json()) apply[name](...parts);
    };

    const call = (path, body) =>
      (queue = queue.then(() => ask(path, body)).catch(() => report("The server cannot be reached.")));

    const happened = (node, name, value, key, checked, x, y, passed) =>
      call("event", [session, node, name, key, checked, x, y, passed, [...held.values()].join("\t"), value].join("\n"));

    let waiting = 0;

    const mark = (element, busy) => element.toggleAttribute("data-busy", busy);

    emit = (node, name, value, key, checked, x = 0, y = 0, passed = 0) => {
      const sender = nodes.get(node);

      mark(sender, true);
      mark(document.body, ++waiting > 0);

      happened(node, name, value, key, checked, x, y, passed).then(() => {
        mark(sender, false);
        mark(document.body, --waiting > 0);
      });
    };

    addEventListener("pagehide", () => navigator.sendBeacon(`${server}/leave`, session));

    let ticking = false;

    tick = (node, name, passed) => {
      if (ticking) return false;

      ticking = true;
      happened(node, name, "", "", 0, 0, 0, passed).then(() => (ticking = false));
    };

    visit = (path) => emit(0, "visit", path, "", 0);

    return call("join", address());
  }

  emit = (node, name, value, key, checked, x = 0, y = 0, passed = 0) =>
    wasm.rustscript_dispatch(node, ...pass(name), ...pass(value), ...pass(key), checked, x, y, passed);

  wasm = (await WebAssembly.instantiateStreaming(fetch(app), imports)).instance.exports;
  tick = (node, name, passed) => emit(node, name, "", "", 0, 0, 0, passed);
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
