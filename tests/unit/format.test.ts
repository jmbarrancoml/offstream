import * as fc from "fast-check";
import { afterEach, describe, expect, test, vi } from "vitest";
import { address, bytes, clock, day, folderName, moment, parseClock, wait } from "@/lib/format";

describe("bytes", () => {
  test.each([
    [0, "0 bytes"],
    [999, "999 bytes"],
    [1000, "1 KB"],
    [304_900_000, "305 MB"],
    [2_449_000_000, "2.4 GB"],
    [9_960_000, "10 MB"],
    [999_999_999, "1.0 GB"],
    [5e15, "5000 TB"],
  ])("%d is %s", (value, text) => expect(bytes(value)).toBe(text));

  test("is never more than 5 % off, and never says 1000 of a unit that has a next one", () =>
    fc.assert(
      // Below 10 KB it has no decimals.
      fc.property(fc.integer({ min: 10_000, max: 1e14 }), (value) => {
        const [number, unit] = bytes(value).split(" ");
        const real = Number(number) * 1000 ** ["bytes", "KB", "MB", "GB", "TB"].indexOf(unit);
        expect(Math.abs(real / value - 1)).toBeLessThan(0.05);
        expect(Number(number)).toBeLessThan(1000);
      }),
    ));
});

describe("clock", () => {
  test.each([
    [0, false, "0:00"],
    [75, false, "1:15"],
    [59.6, false, "1:00"],
    [3675, false, "1:01:15"],
    [75.4, true, "1:15.4"],
    [75, true, "1:15"],
    [3599.96, true, "59:59.9"],
  ])("%d is %s", (seconds, tenths, text) => expect(clock(seconds, tenths)).toBe(text));

  test("comes back the same when you type it", () =>
    fc.assert(
      fc.property(fc.integer({ min: 0, max: 400_000 }), (tenths) => {
        expect(parseClock(clock(tenths / 10, true))).toBeCloseTo(tenths / 10, 5);
        expect(parseClock(clock(Math.floor(tenths / 10)))).toBe(Math.floor(tenths / 10));
      }),
    ));
});

describe("parseClock", () => {
  test.each([
    ["75", 75],
    ["1:15", 75],
    ["1:01:15.5", 3675.5],
    ["1:15,5", 75.5],
    ["1m15s", 75],
    ["1h 2m 3s", 3723],
    ["2h", 7200],
    ["  90 ", 90],
  ])("reads %s", (text, seconds) => expect(parseClock(text)).toBe(seconds));

  test.each(["", " ", "abc", "1:2:3:4", "1:", ":30", "-5", "1:123", "1.2.3"])("doesn't take %j for a time", (text) => expect(parseClock(text)).toBeNull());

  test("gives a number or nothing, whatever people type", () =>
    fc.assert(
      fc.property(fc.string(), (text) => {
        const seconds = parseClock(text);
        expect(seconds === null || (Number.isFinite(seconds) && seconds >= 0)).toBe(true);
      }),
    ));
});

describe("wait", () => {
  test.each([
    [0, "1 s"],
    [59.7, "1 min 0 s"],
    [74, "1 min 14 s"],
    [599.7, "10 min"],
    [3599.9, "1 h 0 min"],
    [7199, "2 h 0 min"],
    [5400, "1 h 30 min"],
  ])("%d is %s", (seconds, text) => expect(wait(seconds)).toBe(text));

  test("never says 60 of anything", () => fc.assert(fc.property(fc.double({ min: 0, max: 1e6, noNaN: true }), (seconds) => !/\b60 /.test(wait(seconds)))));
});

describe("moment", () => {
  afterEach(() => void vi.useRealTimers());
  const at = (text: string) => new Date(text).getTime() / 1000;

  test("says today, tomorrow and yesterday, and the day when it is further", () => {
    vi.useFakeTimers({ now: new Date("2026-12-25T23:30:00+01:00") });
    expect(moment(at("2026-12-25T00:05:00+01:00"))).toBe("today, 00:05");
    expect(moment(at("2026-12-26T02:00:00+01:00"))).toBe("tomorrow, 02:00");
    expect(moment(at("2026-12-24T18:30:00+01:00"))).toBe("yesterday, 18:30");
    expect(moment(at("2026-12-20T18:30:00+01:00"))).toBe(day(at("2026-12-20T18:30:00+01:00")));
  });

  test("the night when the hour changes still has the right day", () => {
    vi.useFakeTimers({ now: new Date("2026-03-28T12:00:00+01:00") });
    expect(moment(at("2026-03-29T12:00:00+02:00"))).toBe("tomorrow, 12:00");
    vi.setSystemTime(new Date("2026-10-25T12:00:00+01:00"));
    expect(moment(at("2026-10-24T12:00:00+02:00"))).toBe("yesterday, 12:00");
  });
});

test("an address loses only what all of them have", () => {
  expect(address("https://www.youtube.com/watch?v=1")).toBe("youtube.com/watch?v=1");
  expect(address("http://example.com/www.html")).toBe("example.com/www.html");
});

test("a folder has a name, also the root", () => {
  expect(folderName("/Users/me/Downloads")).toBe("Downloads");
  expect(folderName("/Users/me/Downloads//")).toBe("Downloads");
  expect(folderName("/")).toBe("/");
});
