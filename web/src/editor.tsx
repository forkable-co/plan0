// Rich-text page editor built on TipTap. Phase 1: formatting toolbar,
// selection bubble menu, inline link popover, and a placeholder. Content is
// still stored as Markdown (via tiptap-markdown) so the data model is unchanged.
import {
  useEffect,
  useState,
  useRef,
  type ReactNode,
} from "react";
import { EditorContent, useEditor, type Editor } from "@tiptap/react";
import { BubbleMenu } from "@tiptap/react/menus";
import StarterKit from "@tiptap/starter-kit";
import { Markdown } from "tiptap-markdown";
import Placeholder from "@tiptap/extension-placeholder";
import { Icon } from "./icons";
import type { IconName } from "./icons";
import { SlashCommand } from "./slash";

export function getMarkdown(editor: Editor): string {
  return (
    editor.storage as unknown as { markdown: { getMarkdown(): string } }
  ).markdown.getMarkdown();
}

// Re-render the subscribing component whenever the editor state changes, so
// toolbar active-states stay in sync with the cursor/selection.
function useEditorTick(editor: Editor | null) {
  const [, setTick] = useState(0);
  useEffect(() => {
    if (!editor) return;
    const bump = () => setTick((t) => t + 1);
    editor.on("transaction", bump);
    editor.on("selectionUpdate", bump);
    return () => {
      editor.off("transaction", bump);
      editor.off("selectionUpdate", bump);
    };
  }, [editor]);
}

type TbButton = {
  name: IconName;
  title: string;
  isActive?: () => boolean;
  run: () => void;
};

function TbIcon({ b }: { b: TbButton }) {
  const active = b.isActive?.() ?? false;
  return (
    <button
      type="button"
      className={"tb-btn" + (active ? " active" : "")}
      title={b.title}
      aria-label={b.title}
      aria-pressed={active}
      // Keep focus in the editor so the command applies to the selection.
      onMouseDown={(e) => e.preventDefault()}
      onClick={b.run}
    >
      <Icon name={b.name} size={16} />
    </button>
  );
}

function Toolbar({
  editor,
  onLink,
}: {
  editor: Editor;
  onLink: () => void;
}) {
  useEditorTick(editor);
  const chain = () => editor.chain().focus();
  const heading = (level: 1 | 2 | 3) => (
    <button
      type="button"
      className={
        "tb-btn tb-text" + (editor.isActive("heading", { level }) ? " active" : "")
      }
      title={`Heading ${level}`}
      aria-label={`Heading ${level}`}
      aria-pressed={editor.isActive("heading", { level })}
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => chain().toggleHeading({ level }).run()}
    >
      H{level}
    </button>
  );

  const marks: TbButton[] = [
    { name: "bold", title: "Bold (⌘B)", isActive: () => editor.isActive("bold"), run: () => chain().toggleBold().run() },
    { name: "italic", title: "Italic (⌘I)", isActive: () => editor.isActive("italic"), run: () => chain().toggleItalic().run() },
    { name: "strike", title: "Strikethrough", isActive: () => editor.isActive("strike"), run: () => chain().toggleStrike().run() },
    { name: "code", title: "Inline code", isActive: () => editor.isActive("code"), run: () => chain().toggleCode().run() },
  ];
  const blocks: TbButton[] = [
    { name: "listBullet", title: "Bullet list", isActive: () => editor.isActive("bulletList"), run: () => chain().toggleBulletList().run() },
    { name: "listOrdered", title: "Numbered list", isActive: () => editor.isActive("orderedList"), run: () => chain().toggleOrderedList().run() },
    { name: "quote", title: "Quote", isActive: () => editor.isActive("blockquote"), run: () => chain().toggleBlockquote().run() },
    { name: "codeBlock", title: "Code block", isActive: () => editor.isActive("codeBlock"), run: () => chain().toggleCodeBlock().run() },
  ];

  return (
    <div className="editor-toolbar" role="toolbar" aria-label="Formatting">
      {heading(1)}
      {heading(2)}
      {heading(3)}
      <span className="tb-sep" />
      {marks.map((b) => (
        <TbIcon key={b.name} b={b} />
      ))}
      <span className="tb-sep" />
      {blocks.map((b) => (
        <TbIcon key={b.name} b={b} />
      ))}
      <span className="tb-sep" />
      <button
        type="button"
        className={"tb-btn" + (editor.isActive("link") ? " active" : "")}
        title="Link"
        aria-label="Link"
        aria-pressed={editor.isActive("link")}
        onMouseDown={(e) => e.preventDefault()}
        onClick={onLink}
      >
        <Icon name="link" size={16} />
      </button>
      <button
        type="button"
        className="tb-btn"
        title="Divider"
        aria-label="Divider"
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => chain().setHorizontalRule().run()}
      >
        <Icon name="minus" size={16} />
      </button>
      <button
        type="button"
        className="tb-btn"
        title="Clear formatting"
        aria-label="Clear formatting"
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => chain().unsetAllMarks().clearNodes().run()}
      >
        <Icon name="eraser" size={16} />
      </button>
    </div>
  );
}

// Compact selection toolbar that floats above highlighted text.
function Bubble({ editor, onLink }: { editor: Editor; onLink: () => void }) {
  useEditorTick(editor);
  const chain = () => editor.chain().focus();
  const b = (name: IconName, title: string, active: boolean, run: () => void): ReactNode => (
    <button
      key={name}
      type="button"
      className={"tb-btn" + (active ? " active" : "")}
      title={title}
      aria-label={title}
      aria-pressed={active}
      onMouseDown={(e) => e.preventDefault()}
      onClick={run}
    >
      <Icon name={name} size={15} />
    </button>
  );
  return (
    <BubbleMenu
      editor={editor}
      className="bubble"
      options={{ placement: "top" }}
      shouldShow={({ editor, from, to }) =>
        from !== to && !editor.isActive("codeBlock")
      }
    >
      {b("bold", "Bold", editor.isActive("bold"), () => chain().toggleBold().run())}
      {b("italic", "Italic", editor.isActive("italic"), () => chain().toggleItalic().run())}
      {b("strike", "Strikethrough", editor.isActive("strike"), () => chain().toggleStrike().run())}
      {b("code", "Inline code", editor.isActive("code"), () => chain().toggleCode().run())}
      <span className="tb-sep" />
      {b("link", "Link", editor.isActive("link"), onLink)}
    </BubbleMenu>
  );
}

function LinkPopover({
  editor,
  initialHref,
  onClose,
}: {
  editor: Editor;
  initialHref: string;
  onClose: () => void;
}) {
  const [url, setUrl] = useState(initialHref);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);

  function apply() {
    const href = url.trim();
    if (!href) {
      editor.chain().focus().extendMarkRange("link").unsetLink().run();
      onClose();
      return;
    }
    const normalized = /^(https?:|mailto:|\/)/i.test(href) ? href : `https://${href}`;
    const { from, to } = editor.state.selection;
    if (from === to) {
      // No selection: insert the URL as its own linked text.
      editor
        .chain()
        .focus()
        .insertContent({
          type: "text",
          text: href,
          marks: [{ type: "link", attrs: { href: normalized } }],
        })
        .run();
    } else {
      editor.chain().focus().extendMarkRange("link").setLink({ href: normalized }).run();
    }
    onClose();
  }

  return (
    <div className="link-pop">
      <input
        ref={ref}
        type="text"
        placeholder="Paste or type a link…"
        value={url}
        onChange={(e) => setUrl(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            apply();
          } else if (e.key === "Escape") {
            e.preventDefault();
            onClose();
          }
        }}
      />
      <button type="button" onClick={apply}>
        <Icon name="check" size={14} /> Apply
      </button>
      {editor.isActive("link") && (
        <button
          type="button"
          className="ghost"
          onClick={() => {
            editor.chain().focus().extendMarkRange("link").unsetLink().run();
            onClose();
          }}
        >
          Remove
        </button>
      )}
    </div>
  );
}

export function PageEditor({
  initial,
  onSave,
  onCancel,
}: {
  initial: string;
  onSave: (md: string) => void;
  onCancel: () => void;
}) {
  const [linkOpen, setLinkOpen] = useState(false);
  const editor = useEditor({
    extensions: [
      StarterKit.configure({
        link: { openOnClick: false, autolink: true },
      }),
      Markdown,
      Placeholder.configure({
        placeholder: "Type ‘/’ for commands, or just start writing…",
      }),
      SlashCommand,
    ],
    content: initial,
  });

  if (!editor) return null;

  function openLink() {
    if (!editor) return;
    setLinkOpen((v) => !v);
  }

  return (
    <div className="editor-wrap">
      <Toolbar editor={editor} onLink={openLink} />
      {linkOpen && (
        <LinkPopover
          editor={editor}
          initialHref={(editor.getAttributes("link").href as string) || ""}
          onClose={() => setLinkOpen(false)}
        />
      )}
      <Bubble editor={editor} onLink={() => setLinkOpen(true)} />
      <div className="editor card">
        <EditorContent editor={editor} className="prose" />
      </div>
      <div className="row editor-actions">
        <button onClick={() => onSave(getMarkdown(editor))}>
          <Icon name="check" size={15} /> Save
        </button>
        <button className="ghost" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}
