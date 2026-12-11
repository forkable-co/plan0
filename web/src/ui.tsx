// Shared UI primitives. The Select here replaces the native <select> across the
// app: the browser's native option popup can't be styled, so we render our own
// portal menu with hover/selected states, colored status dots and keyboard nav,
// to match the design system instead of the janky OS control.
import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Icon } from "./icons";

export type SelectOption = {
  value: string;
  label: ReactNode;
  /** CSS color for a leading status/priority dot. */
  dot?: string;
  disabled?: boolean;
};

type MenuPos = { left: number; top: number; width: number; drop: "down" | "up" };

export function Select({
  value,
  onChange,
  options,
  className,
  placeholder,
  ariaLabel,
  variant = "default",
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  options: SelectOption[];
  className?: string;
  placeholder?: string;
  ariaLabel?: string;
  /** "default" boxed control; "ghost" borderless (inline); "inverse" for dark bars. */
  variant?: "default" | "ghost" | "inverse";
  disabled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [pos, setPos] = useState<MenuPos | null>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const listId = useId();

  const selected = options.find((o) => o.value === value) ?? null;
  const selectedIndex = Math.max(0, options.findIndex((o) => o.value === value));

  const place = useCallback(() => {
    const el = triggerRef.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const vh = window.innerHeight;
    const below = vh - r.bottom;
    const estimate = Math.min(options.length * 34 + 12, 320);
    const drop: "down" | "up" = below < estimate && r.top > below ? "up" : "down";
    setPos({
      left: r.left,
      top: drop === "down" ? r.bottom + 6 : r.top - 6,
      width: r.width,
      drop,
    });
  }, [options.length]);

  // Open: compute position, focus the active option.
  useLayoutEffect(() => {
    if (!open) return;
    place();
    setActive(selectedIndex);
  }, [open, place, selectedIndex]);

  // Move focus into the menu once it has mounted, so arrow keys work.
  useLayoutEffect(() => {
    if (open && pos) menuRef.current?.focus();
  }, [open, pos]);

  // Keep anchored while open; close on outside interaction / scroll / resize.
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (triggerRef.current?.contains(t) || menuRef.current?.contains(t)) return;
      setOpen(false);
    };
    const onScroll = () => setOpen(false);
    const onResize = () => place();
    window.addEventListener("mousedown", onDown, true);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("mousedown", onDown, true);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", onResize);
    };
  }, [open, place]);

  const commit = (v: string) => {
    onChange(v);
    setOpen(false);
    triggerRef.current?.focus();
  };

  const move = (dir: 1 | -1) => {
    setActive((i) => {
      let n = i;
      for (let k = 0; k < options.length; k++) {
        n = (n + dir + options.length) % options.length;
        if (!options[n].disabled) break;
      }
      return n;
    });
  };

  const onTriggerKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (!open) setOpen(true);
      else if (e.key === "ArrowDown") move(1);
      else if (e.key === "ArrowUp") move(-1);
      else commit(options[active]?.value ?? value);
    } else if (e.key === "Escape" && open) {
      setOpen(false);
    }
  };

  const onMenuKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      move(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      move(-1);
    } else if (e.key === "Home") {
      e.preventDefault();
      setActive(0);
    } else if (e.key === "End") {
      e.preventDefault();
      setActive(options.length - 1);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      const o = options[active];
      if (o && !o.disabled) commit(o.value);
    } else if (e.key === "Escape" || e.key === "Tab") {
      setOpen(false);
      triggerRef.current?.focus();
    }
  };

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className={`ui-select ui-select--${variant}${className ? ` ${className}` : ""}`}
        onClick={() => (disabled ? null : setOpen((v) => !v))}
        onKeyDown={onTriggerKey}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={ariaLabel}
        data-open={open || undefined}
      >
        <span className="ui-select-val">
          {selected?.dot && (
            <span className="ui-dot" style={{ background: selected.dot }} />
          )}
          <span className={`ui-select-text${!selected ? " is-placeholder" : ""}`}>
            {selected ? selected.label : placeholder ?? ""}
          </span>
        </span>
        <Chevron />
      </button>
      {open &&
        pos &&
        createPortal(
          <div
            ref={menuRef}
            className="ui-select-menu"
            role="listbox"
            id={listId}
            tabIndex={-1}
            onKeyDown={onMenuKey}
            style={{
              left: pos.left,
              width: Math.max(pos.width, 160),
              ...(pos.drop === "down"
                ? { top: pos.top }
                : { bottom: window.innerHeight - pos.top }),
            }}
          >
            {options.map((o, i) => {
              const isSel = o.value === value;
              return (
                <button
                  key={o.value}
                  type="button"
                  role="option"
                  aria-selected={isSel}
                  disabled={o.disabled}
                  className={`ui-select-opt${i === active ? " is-active" : ""}${
                    isSel ? " is-selected" : ""
                  }`}
                  onMouseEnter={() => setActive(i)}
                  onClick={() => commit(o.value)}
                >
                  {o.dot !== undefined && (
                    <span className="ui-dot" style={{ background: o.dot }} />
                  )}
                  <span className="ui-select-opt-text">{o.label}</span>
                  {isSel && <Icon name="check" size={15} className="ui-select-check" />}
                </button>
              );
            })}
          </div>,
          document.body,
        )}
    </>
  );
}

function Chevron() {
  return (
    <svg
      className="ui-select-chev"
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.4"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M6 9l6 6 6-6" />
    </svg>
  );
}
