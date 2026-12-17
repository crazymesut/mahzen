/**
 * Panel shortcut helpers: turning a key press into an accelerator string the
 * global-shortcut plugin understands, and showing one the way the OS writes it.
 */

const MODIFIER_KEYS = new Set(["Meta", "Control", "Alt", "Shift", "OS", "Super", "Hyper"]);

/** Accelerator key name for `KeyboardEvent.code`, or null for keys we do not accept. */
function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1\d|2[0-4])$/.test(code)) return code;
  const named: Record<string, string> = {
    Space: "Space",
    Enter: "Enter",
    Tab: "Tab",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Minus: "-",
    Equal: "=",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Backslash: "\\",
    Semicolon: ";",
    Quote: "'",
    BracketLeft: "[",
    BracketRight: "]",
    Backquote: "`",
  };
  return named[code] ?? null;
}

/** Builds an accelerator from a key press; needs at least one modifier besides Shift. */
export function fromEvent(event: KeyboardEvent, mac: boolean): string | null {
  if (MODIFIER_KEYS.has(event.key)) return null;
  const key = keyName(event.code);
  if (!key) return null;
  const parts: string[] = [];
  if (event.ctrlKey) parts.push(mac ? "Control" : "CommandOrControl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push(mac ? "CommandOrControl" : "Super");
  if (!parts.some((p) => p !== "Shift")) return null;
  return [...parts, key].join("+");
}

/** Shows an accelerator: "⌥ ⌘ D" on macOS, "Ctrl + Alt + D" elsewhere. */
export function display(accelerator: string, mac: boolean): string {
  const tokens = accelerator.split("+").filter(Boolean);
  const mods = new Set<string>();
  let key = "";
  for (const token of tokens) {
    switch (token.toLowerCase()) {
      case "commandorcontrol":
      case "cmdorctrl":
        mods.add(mac ? "cmd" : "ctrl");
        break;
      case "command":
      case "cmd":
      case "super":
      case "meta":
        mods.add(mac ? "cmd" : "super");
        break;
      case "control":
      case "ctrl":
        mods.add("ctrl");
        break;
      case "alt":
      case "option":
        mods.add("alt");
        break;
      case "shift":
        mods.add("shift");
        break;
      default:
        key = token.length === 1 ? token.toUpperCase() : token;
    }
  }
  if (mac) {
    const symbols: [string, string][] = [["ctrl", "⌃"], ["alt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]];
    return [...symbols.filter(([m]) => mods.has(m)).map(([, s]) => s), key].join(" ");
  }
  const names: [string, string][] = [["ctrl", "Ctrl"], ["alt", "Alt"], ["shift", "Shift"], ["super", "Super"]];
  return [...names.filter(([m]) => mods.has(m)).map(([, n]) => n), key].join(" + ");
}
