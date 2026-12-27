// plan0's UI primitives come from @forkable-co/ui — the shared 0-suite
// component library (headless Base UI primitives, styled from
// @forkable-co/tokens). This module is a thin adapter so every call site keeps
// importing from "./ui" unchanged:
//   • Select is re-exported as-is (it needs no app wiring).
//   • DatePicker is wrapped to inject plan0's i18n — the active locale and the
//     translated control labels — since the kit's DatePicker is i18n-neutral.
import { DatePicker as BaseDatePicker } from "@forkable-co/ui";
import type { DatePickerProps } from "@forkable-co/ui";
import { t, activeLocale } from "./i18n/runtime";

export { Select } from "@forkable-co/ui";
export type { SelectOption } from "@forkable-co/ui";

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
