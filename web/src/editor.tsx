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
import Image from "@tiptap/extension-image";
import TaskList from "@tiptap/extension-task-list";
import TaskItem from "@tiptap/extension-task-item";
import { Icon } from "./icons";
import type { IconName } from "./icons";
import { SlashCommand, setImagePicker } from "./slash";
import { t } from "./i18n";

// Upload an image to the page's attachments and return a same-origin URL that
// works as an <img> src in both the editor and the rendered Markdown view.
async function uploadImage(pageId: string, file: File): Promise<string | null> {
  try {
    const res = await fetch(
      `/v1/pages/${pageId}/attachments?filename=${encodeURIComponent(file.name)}`,
      {
        method: "POST",
        credentials: "include",
        headers: { "Content-Type": file.type || "application/octet-stream" },
        body: file,
      },
    );
    if (!res.ok) return null;
    const data = (await res.json()) as { id: string };
    return `/v1/attachments/${data.id}`;
  } catch {
    return null;
  }
}

function imageFilesFrom(list?: FileList | null): File[] {
  if (!list) return [];
  return Array.from(list).filter((f) => f.type.startsWith("image/"));
}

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
  onImage,
}: {
  editor: Editor;
  onLink: () => void;
  onImage?: () => void;
}) {
  useEditorTick(editor);
  const chain = () => editor.chain().focus();
  const heading = (level: 1 | 2 | 3) => (
    <button
      type="button"
      className={
        "tb-btn tb-text" + (editor.isActive("heading", { level }) ? " active" : "")
      }
      title={t("Heading {level}", { level })}
      aria-label={t("Heading {level}", { level })}
      aria-pressed={editor.isActive("heading", { level })}
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => chain().toggleHeading({ level }).run()}
    >
      {t("H{level}", { level })}
    </button>
  );

  const marks: TbButton[] = [
    { name: "bold", title: t("Bold (⌘B)"), isActive: () => editor.isActive("bold"), run: () => chain().toggleBold().run() },
    { name: "italic", title: t("Italic (⌘I)"), isActive: () => editor.isActive("italic"), run: () => chain().toggleItalic().run() },
    { name: "strike", title: t("Strikethrough"), isActive: () => editor.isActive("strike"), run: () => chain().toggleStrike().run() },
    { name: "code", title: t("Inline code"), isActive: () => editor.isActive("code"), run: () => chain().toggleCode().run() },
  ];
  const blocks: TbButton[] = [
    { name: "listBullet", title: t("Bullet list"), isActive: () => editor.isActive("bulletList"), run: () => chain().toggleBulletList().run() },
    { name: "listOrdered", title: t("Numbered list"), isActive: () => editor.isActive("orderedList"), run: () => chain().toggleOrderedList().run() },
    { name: "checkSquare", title: t("To-do list"), isActive: () => editor.isActive("taskList"), run: () => chain().toggleTaskList().run() },
    { name: "quote", title: t("Quote"), isActive: () => editor.isActive("blockquote"), run: () => chain().toggleBlockquote().run() },
    { name: "codeBlock", title: t("Code block"), isActive: () => editor.isActive("codeBlock"), run: () => chain().toggleCodeBlock().run() },
  ];

  return (
    <div className="editor-toolbar" role="toolbar" aria-label={t("Formatting")}>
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
        title={t("Link")}
        aria-label={t("Link")}
        aria-pressed={editor.isActive("link")}
        onMouseDown={(e) => e.preventDefault()}
        onClick={onLink}
      >
        <Icon name="link" size={16} />
      </button>
      {onImage && (
        <button
          type="button"
          className="tb-btn"
          title={t("Image")}
          aria-label={t("Image")}
          onMouseDown={(e) => e.preventDefault()}
          onClick={onImage}
        >
          <Icon name="image" size={16} />
        </button>
      )}
      <button
        type="button"
        className="tb-btn"
        title={t("Divider")}
        aria-label={t("Divider")}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => chain().setHorizontalRule().run()}
      >
        <Icon name="minus" size={16} />
      </button>
      <button
        type="button"
        className="tb-btn"
        title={t("Clear formatting")}
        aria-label={t("Clear formatting")}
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
        from !== to &&
        !editor.isActive("codeBlock") &&
        !editor.isActive("image")
      }
    >
      {b("bold", t("Bold"), editor.isActive("bold"), () => chain().toggleBold().run())}
      {b("italic", t("Italic"), editor.isActive("italic"), () => chain().toggleItalic().run())}
      {b("strike", t("Strikethrough"), editor.isActive("strike"), () => chain().toggleStrike().run())}
      {b("code", t("Inline code"), editor.isActive("code"), () => chain().toggleCode().run())}
      <span className="tb-sep" />
      {b("link", t("Link"), editor.isActive("link"), onLink)}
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
        placeholder={t("Paste or type a link…")}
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
        <Icon name="check" size={14} /> {t("Apply")}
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
          {t("Remove")}
        </button>
      )}
    </div>
  );
}

export function PageEditor({
  pageId,
  initial,
  onSave,
  onCancel,
}: {
  // When pageId is omitted (e.g. a card description), image upload is disabled.
  pageId?: string;
  initial: string;
  onSave: (md: string) => void;
  onCancel: () => void;
}) {
  const [linkOpen, setLinkOpen] = useState(false);
  const editorRef = useRef<Editor | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);

  const insertImages = (files: File[]) => {
    if (!pageId) return;
    for (const file of files) {
      void uploadImage(pageId, file).then((src) => {
        if (src) editorRef.current?.chain().focus().setImage({ src, alt: file.name }).run();
      });
    }
  };

  const editor = useEditor({
    extensions: [
      StarterKit.configure({
        link: { openOnClick: false, autolink: true },
      }),
      Markdown,
      Image.configure({ inline: false }),
      TaskList,
      TaskItem.configure({ nested: true }),
      Placeholder.configure({
        placeholder: t("Type ‘/’ for commands, or just start writing…"),
      }),
      SlashCommand,
    ],
    content: initial,
    editorProps: {
      handlePaste: (_view, event) => {
        const imgs = imageFilesFrom(event.clipboardData?.files);
        if (imgs.length === 0) return false;
        insertImages(imgs);
        return true;
      },
      handleDrop: (_view, event) => {
        const dt = (event as DragEvent).dataTransfer;
        const imgs = imageFilesFrom(dt?.files);
        if (imgs.length === 0) return false;
        event.preventDefault();
        insertImages(imgs);
        return true;
      },
    },
  });
  editorRef.current = editor;

  // Let the "/Image" slash command open this editor's file picker (only when
  // images are supported, i.e. a pageId is provided).
  useEffect(() => {
    if (!pageId) return;
    setImagePicker(() => fileRef.current?.click());
    return () => setImagePicker(null);
  }, [pageId]);

  if (!editor) return null;

  function openLink() {
    if (!editor) return;
    setLinkOpen((v) => !v);
  }

  return (
    <div className="editor-wrap">
      <Toolbar
        editor={editor}
        onLink={openLink}
        onImage={pageId ? () => fileRef.current?.click() : undefined}
      />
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
      {pageId && (
        <input
          ref={fileRef}
          type="file"
          accept="image/*"
          multiple
          style={{ display: "none" }}
          onChange={(e) => {
            insertImages(imageFilesFrom(e.target.files));
            e.target.value = "";
          }}
        />
      )}
      <div className="row editor-actions">
        <button onClick={() => onSave(getMarkdown(editor))}>
          <Icon name="check" size={15} /> {t("Save")}
        </button>
        <button className="ghost" onClick={onCancel}>
          {t("Cancel")}
        </button>
      </div>
    </div>
  );
}
