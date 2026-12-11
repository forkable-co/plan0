// Notion-style "/" command menu. Typing "/" opens a filterable list of block
// types; selecting one replaces the "/query" text with that block.
import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useState,
  type Ref,
} from "react";
import { Extension, type Editor, type Range } from "@tiptap/core";
import Suggestion, {
  type SuggestionOptions,
  type SuggestionProps,
  type SuggestionKeyDownProps,
} from "@tiptap/suggestion";
import { ReactRenderer } from "@tiptap/react";
import { Icon, type IconName } from "./icons";
import { t } from "./i18n";

type Cmd = {
  title: string;
  desc: string;
  icon: IconName;
  keywords: string[];
  run: (editor: Editor, range: Range) => void;
};

// The active editor registers how to open its image picker, so the "/Image"
// command can trigger the same upload flow as the toolbar button.
let imagePicker: (() => void) | null = null;
export function setImagePicker(fn: (() => void) | null) {
  imagePicker = fn;
}

const COMMANDS: Cmd[] = [
  {
    title: "Text",
    desc: "Plain paragraph",
    icon: "file",
    keywords: ["paragraph", "body", "p"],
    run: (e, r) => e.chain().focus().deleteRange(r).setParagraph().run(),
  },
  {
    title: "Heading 1",
    desc: "Large section heading",
    icon: "layout",
    keywords: ["h1", "title", "big"],
    run: (e, r) =>
      e.chain().focus().deleteRange(r).setNode("heading", { level: 1 }).run(),
  },
  {
    title: "Heading 2",
    desc: "Medium section heading",
    icon: "layout",
    keywords: ["h2", "subtitle"],
    run: (e, r) =>
      e.chain().focus().deleteRange(r).setNode("heading", { level: 2 }).run(),
  },
  {
    title: "Heading 3",
    desc: "Small section heading",
    icon: "layout",
    keywords: ["h3"],
    run: (e, r) =>
      e.chain().focus().deleteRange(r).setNode("heading", { level: 3 }).run(),
  },
  {
    title: "Bullet list",
    desc: "A simple bulleted list",
    icon: "listBullet",
    keywords: ["unordered", "ul", "point"],
    run: (e, r) => e.chain().focus().deleteRange(r).toggleBulletList().run(),
  },
  {
    title: "Numbered list",
    desc: "A list with ordering",
    icon: "listOrdered",
    keywords: ["ordered", "ol", "number"],
    run: (e, r) => e.chain().focus().deleteRange(r).toggleOrderedList().run(),
  },
  {
    title: "To-do list",
    desc: "Track tasks with checkboxes",
    icon: "checkSquare",
    keywords: ["task", "todo", "checkbox", "check"],
    run: (e, r) => e.chain().focus().deleteRange(r).toggleTaskList().run(),
  },
  {
    title: "Image",
    desc: "Upload a picture",
    icon: "image",
    keywords: ["img", "picture", "photo", "upload"],
    run: (e, r) => {
      e.chain().focus().deleteRange(r).run();
      imagePicker?.();
    },
  },
  {
    title: "Quote",
    desc: "Capture a quotation",
    icon: "quote",
    keywords: ["blockquote", "cite"],
    run: (e, r) => e.chain().focus().deleteRange(r).toggleBlockquote().run(),
  },
  {
    title: "Code block",
    desc: "Preformatted code",
    icon: "codeBlock",
    keywords: ["pre", "snippet", "fence"],
    run: (e, r) => e.chain().focus().deleteRange(r).toggleCodeBlock().run(),
  },
  {
    title: "Divider",
    desc: "Horizontal rule",
    icon: "minus",
    keywords: ["hr", "rule", "separator", "line"],
    run: (e, r) => e.chain().focus().deleteRange(r).setHorizontalRule().run(),
  },
];

function filter(query: string): Cmd[] {
  const q = query.toLowerCase().trim();
  if (!q) return COMMANDS;
  return COMMANDS.filter(
    (c) =>
      c.title.toLowerCase().includes(q) ||
      c.keywords.some((k) => k.includes(q)),
  );
}

type ListProps = SuggestionProps<Cmd>;
export type SlashRef = { onKeyDown: (p: SuggestionKeyDownProps) => boolean };

const SlashList = forwardRef(function SlashList(
  props: ListProps,
  ref: Ref<SlashRef>,
) {
  const [selected, setSelected] = useState(0);
  useEffect(() => setSelected(0), [props.items]);

  const pick = (i: number) => {
    const item = props.items[i];
    if (item) props.command(item);
  };

  useImperativeHandle(ref, () => ({
    onKeyDown: ({ event }) => {
      if (props.items.length === 0) return false;
      if (event.key === "ArrowDown") {
        setSelected((s) => (s + 1) % props.items.length);
        return true;
      }
      if (event.key === "ArrowUp") {
        setSelected((s) => (s - 1 + props.items.length) % props.items.length);
        return true;
      }
      if (event.key === "Enter") {
        pick(selected);
        return true;
      }
      return false;
    },
  }));

  if (props.items.length === 0) {
    return (
      <div className="slash-menu">
        <div className="slash-empty">{t("No matching blocks")}</div>
      </div>
    );
  }

  return (
    <div className="slash-menu">
      {props.items.map((item, i) => (
        <button
          key={item.title}
          type="button"
          className={"slash-item" + (i === selected ? " active" : "")}
          onMouseEnter={() => setSelected(i)}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => pick(i)}
        >
          <span className="slash-ic">
            <Icon name={item.icon} size={16} />
          </span>
          <span className="slash-txt">
            <span className="slash-title">{t(item.title)}</span>
            <span className="slash-desc">{t(item.desc)}</span>
          </span>
        </button>
      ))}
    </div>
  );
});

function renderSlash() {
  let component: ReactRenderer<SlashRef, ListProps> | null = null;
  let el: HTMLDivElement | null = null;

  const place = (rect: DOMRect | null | undefined) => {
    if (!el || !rect) return;
    el.style.left = `${rect.left + window.scrollX}px`;
    el.style.top = `${rect.bottom + window.scrollY + 6}px`;
  };

  return {
    onStart: (props: ListProps) => {
      component = new ReactRenderer(SlashList, {
        props,
        editor: props.editor,
      });
      el = document.createElement("div");
      el.className = "slash-pop";
      el.appendChild(component.element);
      document.body.appendChild(el);
      place(props.clientRect?.());
    },
    onUpdate: (props: ListProps) => {
      component?.updateProps(props);
      place(props.clientRect?.());
    },
    onKeyDown: (props: SuggestionKeyDownProps) => {
      if (props.event.key === "Escape") {
        el?.remove();
        el = null;
        return true;
      }
      return component?.ref?.onKeyDown(props) ?? false;
    },
    onExit: () => {
      el?.remove();
      el = null;
      component?.destroy();
      component = null;
    },
  };
}

export const SlashCommand = Extension.create({
  name: "slashCommand",
  addOptions() {
    return {
      suggestion: {
        char: "/",
        startOfLine: false,
        command: ({
          editor,
          range,
          props,
        }: {
          editor: Editor;
          range: Range;
          props: Cmd;
        }) => {
          props.run(editor, range);
        },
      } as Partial<SuggestionOptions<Cmd>>,
    };
  },
  addProseMirrorPlugins() {
    return [
      Suggestion<Cmd>({
        editor: this.editor,
        ...this.options.suggestion,
        items: ({ query }: { query: string }) => filter(query),
        render: renderSlash,
      }),
    ];
  },
});
