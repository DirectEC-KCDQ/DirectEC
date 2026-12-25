// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

(page, text) => {
  const KEYS = {
    "\x01": ["Enter", 13], "\x02": ["Backspace", 8], "\t": ["Tab", 9],
    "\x03": ["ArrowLeft", 37], "\x04": ["ArrowRight", 39], "\x05": ["ArrowUp", 38], "\x06": ["ArrowDown", 40],
  };
  let field = page.activeElement;
  while (field?.contentDocument) {
    page = field.contentDocument;
    field = page.activeElement;
  }
  if (!field) return;
  const [key, keyCode] = KEYS[text] ?? [text, 0];
  const press = (kind) => {
    const choices = { key, keyCode, which: keyCode, bubbles: true, cancelable: true, composed: true };
    return field.dispatchEvent(new page.defaultView.KeyboardEvent(kind, choices));
  };
  if (press("keydown")) {
    if (!keyCode) page.execCommand("insertText", false, text);
    else if (key === "Backspace") page.execCommand("delete");
    else if (key === "Enter") {
      if (field.tagName === "TEXTAREA" || field.isContentEditable) page.execCommand("insertText", false, "\n");
      else if (press("keypress")) field.form?.requestSubmit();
    } else if (typeof field.selectionStart === "number") {
      const at = { ArrowLeft: field.selectionStart - 1, ArrowRight: field.selectionEnd + 1 }[key];
      if (at !== undefined) field.setSelectionRange(Math.max(0, at), Math.max(0, at));
    }
  }
  press("keyup");
}
