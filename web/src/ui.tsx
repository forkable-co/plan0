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
import { t, activeLocale } from "./i18n/runtime";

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

// ── DatePicker: a custom calendar popover, because the native <input type=date>
// calendar popup is browser chrome that CSS cannot style. ──
const pad2 = (n: number) => String(n).padStart(2, "0");
const toISO = (d: Date) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
function fromISO(s: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : null;
}
function addDays(d: Date, n: number): Date {
  const r = new Date(d);
  r.setDate(r.getDate() + n);
  return r;
}
const sameDay = (a: Date, b: Date) =>
  a.getFullYear() === b.getFullYear() &&
  a.getMonth() === b.getMonth() &&
  a.getDate() === b.getDate();
function normMonth(y: number, m: number): { y: number; m: number } {
  if (m < 0) return { y: y - 1, m: 11 };
  if (m > 11) return { y: y + 1, m: 0 };
  return { y, m };
}
/** First day of week for a locale as a JS getDay() index (0=Sun..6=Sat). */
function firstDOW(locale: string): number {
  try {
    const l = new Intl.Locale(locale) as Intl.Locale & {
      weekInfo?: { firstDay: number };
      getWeekInfo?: () => { firstDay: number };
    };
    const wi = typeof l.getWeekInfo === "function" ? l.getWeekInfo() : l.weekInfo;
    if (wi?.firstDay) return wi.firstDay % 7; // 7(Sun)→0, 1(Mon)→1…
  } catch {
    /* fall through */
  }
  return locale.toLowerCase().startsWith("en") ? 0 : 1;
}
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function DatePicker({
  value,
  onChange,
  className,
  ariaLabel,
  placeholder = "—",
}: {
  value: string;
  onChange: (value: string | null) => void;
  className?: string;
  ariaLabel?: string;
  placeholder?: string;
}) {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<MenuPos | null>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);

  const locale = activeLocale();
  const selected = fromISO(value);
  const today = new Date();
  const [view, setView] = useState(() => {
    const d = selected ?? today;
    return { y: d.getFullYear(), m: d.getMonth() };
  });
  const [active, setActive] = useState<Date>(() => selected ?? today);

  const place = useCallback(() => {
    const el = triggerRef.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const below = window.innerHeight - r.bottom;
    const drop: "down" | "up" = below < 332 && r.top > below ? "up" : "down";
    setPos({ left: r.left, top: drop === "down" ? r.bottom + 6 : r.top - 6, width: r.width, drop });
  }, []);

  // On open: re-sync the view to the current value and position the popover.
  useLayoutEffect(() => {
    if (!open) return;
    const d = fromISO(value) ?? new Date();
    setView({ y: d.getFullYear(), m: d.getMonth() });
    setActive(d);
    place();
  }, [open, value, place]);

  useLayoutEffect(() => {
    if (open && pos) popRef.current?.focus();
  }, [open, pos]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const n = e.target as Node;
      if (triggerRef.current?.contains(n) || popRef.current?.contains(n)) return;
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

  const fdow = firstDOW(locale);
  const monthLabel = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(
    new Date(view.y, view.m, 1),
  );
  const narrow = new Intl.DateTimeFormat(locale, { weekday: "narrow" });
  const sundayRef = new Date(2023, 0, 1); // a Sunday
  const weekdays = Array.from({ length: 7 }, (_, i) => narrow.format(addDays(sundayRef, fdow + i)));

  const first = new Date(view.y, view.m, 1);
  const lead = (first.getDay() - fdow + 7) % 7;
  const gridStart = addDays(first, -lead);
  const days = Array.from({ length: 42 }, (_, i) => addDays(gridStart, i));

  const display = selected
    ? new Intl.DateTimeFormat(locale, { day: "2-digit", month: "2-digit", year: "numeric" }).format(
        selected,
      )
    : null;

  const commit = (d: Date) => {
    onChange(toISO(d));
    setOpen(false);
    triggerRef.current?.focus();
  };
  const clear = () => {
    onChange(null);
    setOpen(false);
    triggerRef.current?.focus();
  };
  const shift = (delta: number) =>
    setActive((a) => {
      const n = addDays(a, delta);
      setView({ y: n.getFullYear(), m: n.getMonth() });
      return n;
    });

  const onKey = (e: React.KeyboardEvent) => {
    switch (e.key) {
      case "ArrowLeft": e.preventDefault(); shift(-1); break;
      case "ArrowRight": e.preventDefault(); shift(1); break;
      case "ArrowUp": e.preventDefault(); shift(-7); break;
      case "ArrowDown": e.preventDefault(); shift(7); break;
      case "PageUp": e.preventDefault(); setView((v) => normMonth(v.y, v.m - 1)); break;
      case "PageDown": e.preventDefault(); setView((v) => normMonth(v.y, v.m + 1)); break;
      case "Enter":
      case " ": e.preventDefault(); commit(active); break;
      case "Escape":
      case "Tab": setOpen(false); triggerRef.current?.focus(); break;
    }
  };

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className={`ui-select ui-date${className ? ` ${className}` : ""}`}
        onClick={() => setOpen((v) => !v)}
        aria-label={ariaLabel}
        aria-haspopup="dialog"
        aria-expanded={open}
        data-open={open || undefined}
      >
        <span className={`ui-select-text${!display ? " is-placeholder" : ""}`}>
          {display ?? placeholder}
        </span>
        <Icon name="calendar" size={15} className="ui-date-ic" />
      </button>
      {open &&
        pos &&
        createPortal(
          <div
            ref={popRef}
            className="ui-cal"
            role="dialog"
            aria-label={ariaLabel}
            tabIndex={-1}
            onKeyDown={onKey}
            style={{
              left: pos.left,
              ...(pos.drop === "down"
                ? { top: pos.top }
                : { bottom: window.innerHeight - pos.top }),
            }}
          >
            <div className="ui-cal-head">
              <button
                type="button"
                className="ui-cal-nav ui-cal-prev"
                onClick={() => setView((v) => normMonth(v.y, v.m - 1))}
                aria-label={t("Previous month")}
              >
                <Chevron />
              </button>
              <span className="ui-cal-title">{cap(monthLabel)}</span>
              <button
                type="button"
                className="ui-cal-nav ui-cal-next"
                onClick={() => setView((v) => normMonth(v.y, v.m + 1))}
                aria-label={t("Next month")}
              >
                <Chevron />
              </button>
            </div>
            <div className="ui-cal-grid ui-cal-dow">
              {weekdays.map((w, i) => (
                <span key={i} className="ui-cal-dowc">
                  {w}
                </span>
              ))}
            </div>
            <div className="ui-cal-grid" role="grid">
              {days.map((d, i) => {
                const inMonth = d.getMonth() === view.m;
                const isSel = !!selected && sameDay(d, selected);
                const isToday = sameDay(d, today);
                const isActive = sameDay(d, active);
                return (
                  <button
                    key={i}
                    type="button"
                    tabIndex={-1}
                    aria-selected={isSel}
                    className={`ui-cal-day${inMonth ? "" : " is-out"}${isSel ? " is-sel" : ""}${
                      isToday ? " is-today" : ""
                    }${isActive ? " is-active" : ""}`}
                    onMouseEnter={() => setActive(d)}
                    onClick={() => commit(d)}
                  >
                    {d.getDate()}
                  </button>
                );
              })}
            </div>
            <div className="ui-cal-foot">
              <button type="button" className="ui-cal-link" onClick={clear}>
                {t("Clear")}
              </button>
              <button type="button" className="ui-cal-link" onClick={() => commit(new Date())}>
                {t("Today")}
              </button>
            </div>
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
