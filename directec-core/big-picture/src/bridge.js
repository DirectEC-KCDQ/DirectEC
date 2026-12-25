// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

(() => {
  if (window !== window.top || window.SteamClient) return;
  const port = window.directec;

  const toText = (bytes) => {
    let text = "";
    for (let at = 0; at < bytes.length; at += 0x8000) text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
    return btoa(text);
  };
  const toBytes = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));

  let last = 0;
  const waiting = new Map();
  const listeners = new Map();
  const sockets = new Map();

  const pack = (value) => {
    if (typeof value === "function") {
      listeners.set(++last, value);
      return { $f: last };
    }
    if (value instanceof ArrayBuffer) return { $b: toText(new Uint8Array(value)) };
    if (ArrayBuffer.isView(value)) return { $b: toText(new Uint8Array(value.buffer, value.byteOffset, value.byteLength)) };
    if (typeof value === "bigint") return String(value);
    if (Array.isArray(value)) return value.map(pack);
    if (value && typeof value === "object") {
      return Object.fromEntries(Object.entries(value).map(([name, each]) => [name, pack(each)]));
    }
    return value ?? null;
  };
  const unpack = (value) => {
    if (Array.isArray(value)) return value.map(unpack);
    if (value && typeof value === "object") {
      if (value.$b !== undefined) return toBytes(value.$b).buffer;
      return Object.fromEntries(Object.entries(value).map(([name, each]) => [name, unpack(each)]));
    }
    return value;
  };

  const tell = (message) => port.postMessage(JSON.stringify(message));
  const ask = (path, values) => {
    const id = ++last;
    return new Promise((resolve, reject) => {
      waiting.set(id, [resolve, reject]);
      tell({ i: id, p: path, a: values.map(pack) });
    });
  };

  const receive = (message) => {
    if (message.r !== undefined) {
      const answer = waiting.get(message.r);
      waiting.delete(message.r);
      if (message.e !== undefined) answer?.[1](message.e);
      else answer?.[0]("v" in message ? unpack(message.v) : undefined);
    } else if (message.f !== undefined) {
      listeners.get(message.f)?.(...unpack(message.a));
    } else if (message.s !== undefined) {
      sockets.get(message.s)?.receive(toBytes(message.b).buffer);
    } else if (message.w !== undefined) {
      place(message.w, message.d);
    }
  };
  port.onmessage = ({ data }) => {
    for (const message of JSON.parse(data)) {
      try {
        receive(message);
      } catch (error) {
        setTimeout(() => {
          throw error;
        });
      }
    }
  };

  tell({ i: 0, p: "opened", a: [] });

  const LINES = 720;
  const shape = Math.max(screen.width, screen.height) / Math.min(screen.width, screen.height);
  const measure = document.createElement("meta");
  measure.name = "viewport";
  measure.content = `width=${Math.round(LINES * shape)}, user-scalable=no`;
  const measured = new MutationObserver(() => {
    if (!document.head) return;
    measured.disconnect();
    document.head.append(measure);
  });
  measured.observe(document, { childList: true, subtree: true });

  const frames = new Map();
  const inWindow = (id) => {
    const frame = frames.get(id);
    const size = () => ({ x: 0, y: 0, width: frame?.clientWidth || innerWidth, height: frame?.clientHeight || innerHeight });
    return {
      Close: () => frame?.close(),
      ShowWindow: () => frame && (frame.style.visibility = "visible"),
      HideWindow: () => frame && (frame.style.visibility = "hidden"),
      BringToFront: () => frame && (frame.style.visibility = "visible"),
      GetWindowDimensions: () => Promise.resolve(size()),
      GetWindowRestoreDetails: () => Promise.resolve(""),
      IsWindowMinimized: () => Promise.resolve(false),
      IsWindowMaximized: () => Promise.resolve(true),
      MoveTo: (left, top) => frame && !frame.isMain && Object.assign(frame.style, { left: `${left}px`, top: `${top}px` }),
      ResizeTo: (width, height) => frame && !frame.isMain && Object.assign(frame.style, { width: `${width}px`, height: `${height}px` }),
      GetDefaultMonitorDimensions: () =>
        Promise.resolve({
          nUsableLeft: 0,
          nUsableTop: 0,
          nUsableWidth: innerWidth,
          nUsableHeight: innerHeight,
          nFullLeft: 0,
          nFullTop: 0,
          nFullWidth: innerWidth,
          nFullHeight: innerHeight,
          flHorizontalScale: 1,
          flVerticalScale: 1,
          flMonitorScale: 1,
          strDisplayName: "DirectEC",
        }),
    };
  };

  const views = new Map();
  let chosen = 0;
  const view = (choices) => {
    const id = ++last;
    const heard = {};
    tell({ i: 0, p: "BrowserView.Create", a: [id, pack(choices)] });
    const itself = new Proxy(
      {
        on: (name, listener) => ((heard[name] ??= []).push(listener), itself),
        off: (name, listener) => ((heard[name] = (heard[name] ?? []).filter((each) => each !== listener)), itself),
        SetFocus: (has) => {
          if (has) chosen = id;
          else if (chosen === id) chosen = 0;
          return ask("BrowserView.SetFocus", [id, has]);
        },
      },
      {
        get: (own, name) => {
          if (name in own) return own[name];
          if (typeof name === "symbol" || name === "then") return undefined;
          return (...values) => ask(`BrowserView.${name}`, [id, ...values]);
        },
      },
    );
    views.set(id, { itself, heard });
    return itself;
  };
  const place = (id, event) => {
    const each = views.get(id);
    for (const listener of each?.heard[event.name] ?? []) listener(...unpack(event.values));
  };

  window.directecIsUnder = (x, y) => {
    const main = [...frames.values()].find((frame) => frame.isMain)?.contentDocument;
    const touched = main?.elementFromPoint(x, y);
    if (!touched || touched.childNodes.length || touched.matches("button, input, textarea, img, video, canvas")) return false;
    const { backgroundColor, backgroundImage } = main.defaultView.getComputedStyle(touched);
    return backgroundImage === "none" && /, 0\)$/.test(backgroundColor);
  };

  const type = TYPING;

  const closeMenu = () => {
    const main = [...frames.values()].find((frame) => frame.isMain)?.contentWindow;
    const choices = { key: "Escape", code: "Escape", keyCode: 27, bubbles: true, cancelable: true };
    for (const kind of ["keydown", "keyup"]) main?.document.activeElement?.dispatchEvent(new main.KeyboardEvent(kind, choices));
  };
  const WINDOW_MS = 120;

  const PARTS = new Set([
    "", "Apps", "Auth", "Broadcast", "Browser", "BrowserView", "ClientNotifications", "Cloud", "CloudStorage",
    "CommunityItems", "Console", "Customization", "Downloads", "FamilySharing", "FriendSettings", "Friends", "GameNotes",
    "GameRecording", "GameSessions", "Input", "InstallFolder", "Installs", "MachineStorage", "Messaging", "Music",
    "Notifications", "OpenVR", "OpenVR.Device", "OpenVR.DeviceProperties", "OpenVR.Keyboard", "OpenVR.PathProperties",
    "OpenVR.VRNotifications", "OpenVR.VROverlay", "Overlay", "Parental", "RemotePlay", "RoamingStorage", "Screenshots",
    "ServerBrowser", "Settings", "SharedConnection", "SiteLicense", "Stats", "SteamChina", "Storage", "Streaming", "System",
    "System.Audio", "System.AudioDevices", "System.Devkit", "System.Display", "System.DisplayManager", "System.Dock",
    "System.Network", "System.Network.Device", "System.Network.Device.WirelessNetwork", "System.Perf", "System.UI", "UI",
    "URL", "Updates", "User", "WebChat", "WebUITransport", "Window", "_internal",
  ]);
  const LISTENS = /^Register/;
  const steam = (window) => {
    const own = inWindow(window);
    const known = new Map();
    const make = (path) => {
      if (known.has(path)) return known.get(path);
      const call = (...values) => {
        const name = path.slice(path.lastIndexOf(".") + 1);
        if (path.startsWith("Window.") && own[name]) return own[name](...values);
        if (path === "UI.ExitBigPictureMode") {
          return new Promise((resolve) => setTimeout(resolve, WINDOW_MS)).then(closeMenu).then(() => ask(path, values));
        }
        if (path === "Input.ControllerKeyboardSendText") {
          return chosen ? ask("BrowserView.Type", [chosen, ...values]) : type(document, String(values[0]));
        }
        if (path === "BrowserView.Create") return view(values[0]);
        if (path === "BrowserView.Destroy") {
          const id = [...views].find(([, each]) => each.itself === values[0])?.[0];
          if (chosen === id) chosen = 0;
          views.delete(id);
          return tell({ i: 0, p: path, a: [id ?? 0] });
        }
        if (!LISTENS.test(name)) return ask(path, values);
        const packed = values.map(pack);
        tell({ i: 0, p: path, a: packed });
        const mine = packed.map((value) => value?.$f).filter(Boolean);
        const unregister = () => {
          for (const id of mine) listeners.delete(id);
          tell({ i: 0, p: "unregister", a: mine });
        };
        return { unregister };
      };
      const it = new Proxy(PARTS.has(path) ? {} : call, {
        get: (own, name) => {
          if (typeof name === "symbol" || name === "then" || name === "toJSON") return undefined;
          if (name in own) return typeof own[name] === "function" ? own[name].bind(own) : own[name];
          const inner = path ? `${path}.${name}` : name;
          return missing.has(inner) ? undefined : make(inner);
        },
        has: (_, name) => !missing.has(path ? `${path}.${String(name)}` : name),
      });
      known.set(path, it);
      return it;
    };
    return make("");
  };
  const missing = new Set(MISSING);
  window.SteamClient = steam(0);

  const read = (text) => Object.fromEntries(String(text ?? "").split(",").map((each) => each.split("=").map((side) => side.trim())));
  window.open = (address, name = "", features = "") => {
    const choices = read(features);
    const id = ++last;
    const frame = document.createElement("iframe");
    frame.name = name;
    frame.isMain = name.startsWith("SP BPM");
    frame.style.cssText = "position:fixed;border:0;background:transparent;color-scheme:normal;";
    const px = (value) => `${Math.max(0, parseInt(value) || 0)}px`;
    Object.assign(
      frame.style,
      frame.isMain
        ? { inset: 0, width: "100%", height: "100%", zIndex: 1 }
        : { left: px(choices.left), top: px(choices.top), width: px(choices.width), height: px(choices.height), zIndex: 2, visibility: "hidden" },
    );
    document.documentElement.append(frame);
    frames.set(id, frame);
    const inside = frame.contentWindow;
    frame.close = () => {
      frames.delete(id);
      inside.dispatchEvent(new Event("beforeunload"));
      inside.dispatchEvent(new Event("unload"));
      frame.remove();
    };
    inside.SteamClient = steam(id);
    inside.close = frame.close;
    inside.open = window.open;
    setTimeout(() => inside.postMessage("popup-created", "*"));
    return inside;
  };

  const BACK = BACK_TEXT;
  let texts;
  Object.defineProperty(window, "LocalizationManager", {
    configurable: true,
    get: () => texts,
    set: (manager) => {
      const add = manager.AddTokens;
      manager.AddTokens = function (tokens, others) {
        return add.call(this, "ExitGamepadUI" in tokens ? { ...tokens, ExitGamepadUI: BACK } : tokens, others);
      };
      texts = manager;
    },
  });
  const OF_THE_MACHINE = ["Sleep", "Quit_Sleep"];
  const NEVER = new Set(["#Shutdown", "#Quit_Shutdown", "#Restart", "#Quit_Restart"]);
  import(new URL("REACT_FILE", location.origin).href).then((module) => {
    const react = Object.values(module)
      .map((each) => (typeof each === "function" ? each() : each))
      .find((each) => each?.jsx);
    const { jsx, Fragment } = react;
    const arrow = (values) =>
      jsx("svg", {
        ...values,
        viewBox: "0 0 36 36",
        fill: "none",
        stroke: "currentColor",
        strokeWidth: 3.4,
        strokeLinecap: "round",
        strokeLinejoin: "round",
        children: jsx("path", { d: "M20 6H9a3 3 0 0 0-3 3v18a3 3 0 0 0 3 3h11M15 18h15m-6-6 6 6-6 6" }),
      });
    const leave = () => {
      closeMenu();
      tell({ i: 0, p: "UI.ExitBigPictureMode", a: [] });
    };
    const EMPTY = /\/(gamerecording|remoteplay|ingame|ingamevoice|compatibility)$/i;
    react.jsx = (type, values, key) => {
      if (Array.isArray(values?.pages)) {
        values = { ...values, pages: values.pages.filter((page) => !EMPTY.test(page?.route)) };
      }
      if (NEVER.has(values?.strDisplayNameLocToken)) return null;
      const children = values?.children;
      if (typeof children === "string" && values.onSelected) {
        if (OF_THE_MACHINE.some((name) => texts?.m_mapTokens.get(name) === children)) return null;
      }
      const made = jsx(type, values, key);
      if (key !== "power" || !values?.action) return made;
      const back = jsx(type, { ...values, label: BACK, action: leave, icon: jsx(arrow, {}) }, "directec");
      return jsx(Fragment, { children: [back, made] }, "directec-and-power");
    };
  });

  const Real = window.WebSocket;
  class Local extends EventTarget {
    constructor(address) {
      super();
      this.url = address;
      this.binaryType = "arraybuffer";
      this.readyState = 0;
      this.bufferedAmount = 0;
      this.id = ++last;
      sockets.set(this.id, this);
      setTimeout(() => {
        this.readyState = 1;
        this.say(new Event("open"));
      });
    }
    say(event) {
      this[`on${event.type}`]?.(event);
      this.dispatchEvent(event);
    }
    receive(data) {
      this.say(new MessageEvent("message", { data }));
    }
    send(data) {
      tell({ s: this.id, b: pack(data).$b });
    }
    close() {
      if (this.readyState === 3) return;
      sockets.delete(this.id);
      this.readyState = 3;
      this.say(new CloseEvent("close", { code: 1000, wasClean: true }));
    }
  }
  window.WebSocket = new Proxy(Real, {
    construct: (_, [address, protocols]) =>
      String(address).startsWith("ws://127.0.0.1:") ? new Local(address) : new Real(address, protocols),
  });
})();
