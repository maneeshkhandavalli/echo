import type { Notice } from "./types";

export interface NoticeText {
  title: string;
  detail: string | null;
  tone: "success" | "info" | "warning" | "error";
}

/** User-facing wording for the result of a dictation. */
export function describeNotice(notice: Notice): NoticeText {
  switch (notice.kind) {
    case "inserted":
      return { title: "Inserted", detail: `${notice.chars} characters`, tone: "success" };
    case "copied":
      return { title: "Copied to clipboard", detail: "Press Ctrl+V to paste", tone: "warning" };
    case "noSpeech":
      return { title: "No speech detected", detail: "Nothing was inserted", tone: "info" };
    case "tooShort":
      return { title: "Hold the shortcut while you speak", detail: null, tone: "info" };
    case "cancelled":
      return { title: "Cancelled", detail: null, tone: "info" };
    case "failed":
      return {
        title: notice.retryable ? "Transcription failed" : "Something went wrong",
        detail: notice.message,
        tone: "error",
      };
  }
}
