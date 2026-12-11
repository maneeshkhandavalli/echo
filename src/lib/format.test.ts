import { describe, expect, it } from "vitest";
import { dayLabel, formatBytes, formatClock, formatDuration } from "./format";

describe("format", () => {
  it("formats bytes with sensible precision", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(59_721_011)).toBe("59.7 MB");
    expect(formatBytes(574_041_195)).toBe("574 MB");
    expect(formatBytes(1_624_555_275)).toBe("1.6 GB");
  });

  it("formats clocks and durations", () => {
    expect(formatClock(7_400)).toBe("0:07");
    expect(formatClock(64_000)).toBe("1:04");
    expect(formatDuration(3_400)).toBe("3.4 s");
    expect(formatDuration(65_000)).toBe("1 min 5 s");
  });

  it("labels days relative to now", () => {
    const now = new Date(2026, 11, 11, 15, 0).getTime();
    expect(dayLabel(new Date(2026, 11, 11, 9, 0).getTime(), now)).toBe("Today");
    expect(dayLabel(new Date(2026, 11, 10, 23, 59).getTime(), now)).toBe("Yesterday");
  });
});
