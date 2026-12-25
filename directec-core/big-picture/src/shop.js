// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

(() => {
  if (window !== window.top || window.SteamClient) return;
  const port = window.directecShop;
  const heard = new Set();
  const type = TYPING;
  const tell = (name, text) => port.postMessage(JSON.stringify([String(name), String(text)]));
  port.onmessage = ({ data }) => {
    const [name, text] = JSON.parse(data);
    if (name === "Type") type(document, text);
    else for (const each of heard) each(name, text);
  };
  window.SteamClient = {
    BrowserView: {
      RegisterForMessageFromParent: (listener) => {
        heard.add(listener);
        return { unregister: () => heard.delete(listener) };
      },
      PostMessageToParent: tell,
    },
  };
  const WRITTEN = "textarea, [contenteditable=true], input:not([type]), input:is([type=text], [type=search], [type=email], [type=password], [type=tel], [type=number], [type=url])";
  const call = (message) => (event) => {
    const root = document.documentElement;
    if (root.classList.contains("GamepadMode") || !event.target.matches?.(WRITTEN)) return;
    tell("VirtualKeyboardMessage", JSON.stringify({ message }));
  };
  addEventListener("focusin", call("ShowVirtualKeyboard"));
  addEventListener("focusout", call("HideVirtualKeyboard"));
  tell("", "");
})();
