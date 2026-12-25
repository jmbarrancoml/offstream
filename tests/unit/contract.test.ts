// @vitest-environment node
import { readFileSync } from "node:fs";
import ts from "typescript";
import { describe, expect, test } from "vitest";

// The window is in TypeScript and the core is in Rust, and no compiler checks that they match.
// These tests read the code of both and fail when one changes and the other doesn't.

const root = new URL("../../", import.meta.url).pathname;
const read = (path: string) => readFileSync(root + path, "utf8");

// ---- The types in TypeScript

const program = ts.createProgram(["src/core/types.ts", "src/core/core.ts"].map((path) => root + path), {
  strict: true,
  noEmit: true,
  skipLibCheck: true,
  target: ts.ScriptTarget.ES2022,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  module: ts.ModuleKind.ESNext,
  allowImportingTsExtensions: true,
  paths: { "@/*": [`${root}src/*`] },
});
const checker = program.getTypeChecker();

type Shape = string | { [field: string]: Shape };

const aliases = new Map(
  program
    .getSourceFile(`${root}src/core/types.ts`)!
    .statements.filter(ts.isTypeAliasDeclaration)
    .map((one) => [one.name.text, checker.getTypeAtLocation(one)]),
);
const isObject = (type: ts.Type) => !!(type.flags & ts.TypeFlags.Object);
/** The types that have a name in both. The others are compared by their fields. */
const named = new Set([...aliases].filter(([, type]) => isObject(type)).map(([name]) => name));

function shapeOf(type: ts.Type, itself = false): Shape {
  const name = type.aliasSymbol?.name;
  if (!itself && name === "Partial") return `part of ${shapeOf(type.aliasTypeArguments![0]) as string}`;
  if (!itself && name === "Pick") return shapeOf(type.aliasTypeArguments![0]);
  if (!itself && name && named.has(name)) return name;
  if (type.isUnion()) {
    // "boolean" is the union of true and false.
    if (type.types.every((one) => one.flags & ts.TypeFlags.BooleanLiteral)) return "boolean";
    const rest = type.types.filter((one) => !(one.flags & (ts.TypeFlags.Null | ts.TypeFlags.Undefined)));
    const empty = rest.length < type.types.length ? " or nothing" : "";
    if (rest.every((one) => one.isStringLiteral())) return rest.map((one) => (one as ts.StringLiteralType).value).sort().join("|") + empty;
    const booleans = rest.length === 2 && rest.every((one) => one.flags & ts.TypeFlags.BooleanLiteral);
    if (rest.length !== 1 && !booleans) throw new Error(`Don't know how to compare ${checker.typeToString(type)}`);
    const one = booleans ? "boolean" : shapeOf(rest[0]);
    return typeof one === "string" ? one + empty : { ...one, "": "or nothing" };
  }
  if (checker.isTupleType(type)) return `(${checker.getTypeArguments(type as ts.TypeReference).map((one) => shapeOf(one)).join(", ")})`;
  if (checker.isArrayType(type)) {
    const one = shapeOf(checker.getTypeArguments(type as ts.TypeReference)[0]);
    return `list of ${typeof one === "string" ? one : JSON.stringify(one)}`;
  }
  if (isObject(type))
    return Object.fromEntries(
      type
        .getProperties()
        .map((field) => [field.name, shapeOf(checker.getTypeOfSymbol(field))] as const)
        .sort(([a], [b]) => a.localeCompare(b)),
    );
  return checker.typeToString(type);
}

// ---- The types in Rust

type Declared = { kind: "struct" | "enum"; renames: string | undefined; body: string };
const declared = new Map<string, Declared>();
for (const file of ["src-tauri/core/src/types.rs", "src-tauri/core/src/srt.rs", "src-tauri/src/finder.rs"])
  for (const [, marks, kind, name, body] of read(file).matchAll(/((?:^#\[.*\]\n)*)^(?:pub )?(struct|enum) (\w+) \{\n([\s\S]*?)^\}/gm))
    if (marks.includes("Serialize")) declared.set(name, { kind: kind as Declared["kind"], renames: marks.match(/rename_all = "([\w-]+)"/)?.[1], body });

/** The name that serde gives to a field or to a variant. */
function renamed(name: string, how: string | undefined): string {
  switch (how) {
    case undefined:
      return name;
    case "lowercase":
      return name.toLowerCase();
    case "camelCase":
      return name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());
    case "kebab-case":
      return name.replace(/(?!^)([A-Z])/g, "-$1").toLowerCase();
    default:
      throw new Error(`Don't know how serde writes ${how}`);
  }
}

function shapeInRust(text: string): Shape {
  const inside = text.match(/^(Option|Vec)<(.+)>$/);
  if (inside) {
    const one = shapeInRust(inside[2]);
    if (inside[1] === "Vec") return `list of ${typeof one === "string" ? one : JSON.stringify(one)}`;
    return typeof one === "string" ? `${one} or nothing` : { ...one, "": "or nothing" };
  }
  if (text === "String") return "string";
  if (text === "bool") return "boolean";
  if (/^([uif](8|16|32|64)|usize)$/.test(text)) return "number";
  if (text === "serde_json::Map<String, serde_json::Value>") return "part of Choice";
  const tuple = text.match(/^\((.+)\)$/);
  if (tuple) return `(${tuple[1].split(", ").map((one) => shapeInRust(one)).join(", ")})`;
  return named.has(text) ? text : fieldsInRust(text);
}

function fieldsInRust(name: string): Shape {
  const found = declared.get(name);
  if (!found) throw new Error(`types.rs has no ${name}`);
  const lines = found.body
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith("//") && !/^#\[(serde\(default( = "\w+")?\)|default)\]$/.test(line));
  if (found.kind === "enum") return lines.map((line) => renamed(line.replace(",", ""), found.renames)).sort().join("|");
  const fields = lines.map((line) => {
    const parts = line.match(/^(?:pub )?(\w+): (.+),$/);
    // An attribute that this test doesn't know could rename the field or remove it.
    if (!parts) throw new Error(`Don't know how to read “${line}” in ${name}`);
    return [renamed(parts[1], found.renames), shapeInRust(parts[2])] as const;
  });
  return Object.fromEntries(fields.sort(([a], [b]) => a.localeCompare(b)));
}

/** The fields that only one side has, and why. */
const onlyInRust: Record<string, string[]> = {
  // The queue fills it in for each video of a list.
  Origin: ["list"],
};
/** Rust accepts any text in these, and TypeScript has the list of values. */
const anyText: Record<string, string[]> = { Settings: ["language", "text", "theme"] };

describe("the shapes that cross between Rust and the window", () => {
  test.each([...aliases.keys()])("%s", (name) => {
    const here = shapeOf(aliases.get(name)!, true);
    const there = fieldsInRust(name);
    if (typeof here === "string" || typeof there === "string") return expect(here).toEqual(there);
    for (const field of onlyInRust[name] ?? []) {
      expect(there, "a field that isn't there any more").toHaveProperty(field);
      delete there[field];
    }
    for (const field of anyText[name] ?? []) {
      expect(there[field]).toBe("string");
      expect(here[field]).toMatch(/\|/);
      there[field] = here[field];
    }
    // If a field is optional in TypeScript, Rust reads it as empty or false when it's missing.
    if (name === "Origin") for (const field of Object.keys(here)) here[field] = (here[field] as string).replace("boolean or nothing", "boolean");
    expect(here).toEqual(there);
  });
});

// ---- The calls

type Question = { name: string; args: string[] };

/** Finds the calls to some functions in a file, with their arguments, like `call("pause", "id")` or `ask("read", { url, all })`. */
function questions(path: string, ...callees: string[]): Question[] {
  const file = ts.createSourceFile(path, read(path), ts.ScriptTarget.ES2022, true);
  const found: Question[] = [];
  const visit = (node: ts.Node) => {
    if (ts.isCallExpression(node) && callees.includes(node.expression.getText()) && node.arguments[0] && ts.isStringLiteral(node.arguments[0])) {
      const [name, ...rest] = node.arguments;
      const args = rest.flatMap((one) => {
        if (ts.isStringLiteral(one)) return [one.text];
        if (!ts.isObjectLiteralExpression(one)) throw new Error(`Don't know what ${one.getText()} brings`);
        return one.properties.flatMap((field) => (ts.isSpreadAssignment(field) ? Object.keys(shapeOf(aliases.get("Found")!, true)) : [field.name!.getText()]));
      });
      found.push({ name: (name as ts.StringLiteral).text, args: args.sort() });
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

const topics = [...read("src/core/api.ts").matchAll(/\bhear(?:<[^(]*>)?\("(\w+)"\)/g)].map(([, topic]) => topic).sort();

const unique = (some: string[]) => [...new Set(some)].sort();

describe("the questions of the window", () => {
  const answers = new Map(
    read("src-tauri/core/src/api.rs")
      .split(/^ {8}(?="\w+"(?: if !guest)? =>)/m)
      .slice(1)
      .map((arm) => {
        const args = [...arm.split(/^ {8}_ =>/m)[0].matchAll(/args\.(?:take|text)(?:::<.+?>)?\("(\w+)"\)|= (choice)\(&mut args\)/g)].map(([, name, choice]) => name ?? choice);
        return [arm.match(/"(\w+)"/)![1], unique(args)] as const;
      }),
  );
  const asked = [...questions("src/core/api.ts", "call", "ask"), ...questions("src/core/tauri.ts", "ask"), ...topics.map((topic) => ({ name: `get_${topic}`, args: [] }))];

  test.each(asked.map((one) => [one.name, one.args] as const))("%s", (name, args) => {
    expect(answers.get(name), `api.rs doesn't answer “${name}”`).toBeDefined();
    expect(args).toEqual(answers.get(name));
  });

  test("the core answers nothing that nobody asks", () => {
    expect([...answers.keys()].filter((name) => !asked.some((one) => one.name === name))).toEqual([]);
  });

  test("the slow ones exist", () => {
    const slow = read("src/core/tauri.ts").match(/new Set\(\[(.+?)\]\)/)![1].split(", ").map((one) => one.slice(1, -1));
    expect(slow.filter((name) => !answers.has(name))).toEqual([]);
  });

  test("the commands of the window are the ones that Tauri has", () => {
    const code = read("src-tauri/src/commands.rs");
    const commands = [...code.matchAll(/#\[tauri::command\]\n(?:async )?fn (\w+)\((.*)\)/g)].map(([, name, parameters]) => ({
      name,
      // Tauri adds these arguments, so the window doesn't send them.
      args: [...parameters.matchAll(/(\w+): ([^,]+)/g)].filter(([, , type]) => !/^(AppHandle|Held|State<)/.test(type)).map(([, one]) => one).sort(),
    }));
    const given = code.match(/generate_handler!\[(.+?)\]/)![1].split(", ");
    expect(unique(given)).toEqual(unique(commands.map(({ name }) => name)));

    // The test can't read the name in `invoke(slow ? "ask_slow" : "ask", …)`, so it adds those two by hand.
    const called = [...questions("src/core/tauri.ts", "invoke", "invoke<string[]>"), ...["ask", "ask_slow"].map((name) => ({ name, args: ["args", "name"] }))];
    const text = read("src/core/tauri.ts");
    expect(unique([...called.map(({ name }) => name), ...(text.includes('invoke<string[]>("take_added")') ? ["take_added"] : [])])).toEqual(unique(given));
    for (const { name, args } of called) expect({ name, args }).toEqual(commands.find((one) => one.name === name));
  });
});

test("the window hears everything that Rust says", () => {
  const said = ["lib", "menu", "tray", "finder"].flatMap((name) => [...read(`src-tauri/src/${name}.rs`).matchAll(/\.emit(?:_to\("main", |\()"(\w+)"/g)].map(([, topic]) => topic));
  const heard = [...topics, ...[...read("src/core/tauri.ts").matchAll(/\b(?:on|listen)(?:<\w+>)?\("(\w+)"/g)].map(([, topic]) => topic)];
  expect(unique(heard)).toEqual(unique(said));
  // The page in a browser asks the HTTP server for the same topics.
  const news = [...read("src-tauri/core/src/voice.rs").matchAll(/say\(Topic::\w+, "(\w+)"/g)].map(([, topic]) => topic);
  expect(unique(news)).toEqual(topics);
});

test("the menu bar only sends you to screens that exist", () => {
  const core = program.getSourceFile(`${root}src/core/core.ts`)!;
  const screens = checker.getTypeAtLocation(core.statements.filter(ts.isTypeAliasDeclaration).find((one) => one.name.text === "Screen")!);
  const sent = [...read("src-tauri/src/menu.rs").match(/((?:"\w+"(?: \| )?)+) => \{\n\s+crate::show/)![1].matchAll(/"(\w+)"/g)].map(([, id]) => id);
  expect(shapeOf(screens)).toBe(sent.sort().join("|"));
});
