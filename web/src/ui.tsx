// plan0's UI primitives now come from @0/ui — the shared 0-suite component
// library (headless Base UI primitives, styled from @0/tokens). This module is
// a thin adapter so every call site keeps importing from "./ui" unchanged:
//   • Select is re-exported as-is (it needs no app wiring).
//   • DatePicker is wrapped to inject plan0's i18n — the active locale and the
//     translated control labels — since @0/ui's DatePicker is i18n-neutral.
import { DatePicker as BaseDatePicker } from "@0/ui";
import type { DatePickerProps } from "@0/ui";
import { t, activeLocale } from "./i18n/runtime";

export { Select } from "@0/ui";
export type { SelectOption } from "@0/ui";

export function DatePicker(props: Omit<DatePickerProps, "locale" | "labels">) {
  return (
    <BaseDatePicker
      {...props}
      locale={activeLocale()}
      labels={{
        previousMonth: t("Previous month"),
        nextMonth: t("Next month"),
        clear: t("Clear"),
        today: t("Today"),
      }}
    />
  );
}
