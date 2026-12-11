import { describe, expect, it } from "vitest";
import { describeNotice } from "./notice";

describe("describeNotice", () => {
  it("tells the user how to recover a copied transcription", () => {
    const text = describeNotice({ kind: "copied", reason: "blocked" });
    expect(text.tone).toBe("warning");
    expect(text.detail).toContain("Ctrl+V");
  });

  it("surfaces failure messages", () => {
    const text = describeNotice({ kind: "failed", message: "No model", retryable: true });
    expect(text.tone).toBe("error");
    expect(text.detail).toBe("No model");
  });
});
