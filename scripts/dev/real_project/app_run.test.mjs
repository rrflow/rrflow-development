import assert from "node:assert/strict";
import test from "node:test";
import { countOf, finishedReading, isPreviewTitle, parseArguments, probe } from "./app_run.mjs";

test("only a window that names itself a preview is driven", () => {
	assert.equal(isPreviewTitle("Connectome Preview"), true);
	assert.equal(isPreviewTitle("rrflow - Connectome Preview"), true);
	assert.equal(isPreviewTitle("Connectome"), false);
	assert.equal(isPreviewTitle("rrflow - Connectome"), false);
	assert.equal(isPreviewTitle(undefined), false);
});

test("reading has finished when Home said so twice in a row with files read", () => {
	const done = { parsed: 20, shown: "Reading this project FINISHED Open runs The last reading pass finished." };
	const working = { parsed: 20, shown: "Reading this project WORKING Open runs Listing the project's files." };
	assert.equal(finishedReading([working, done]), false);
	assert.equal(finishedReading([done, done]), true);
	assert.equal(finishedReading([done, working]), false, "a count that holds still while files are listed again");
	assert.equal(finishedReading([{ ...done, parsed: 0 }, { ...done, parsed: 0 }]), false);
	assert.equal(finishedReading([{ ...done, parsed: { refused: "x" } }, done]), false);
});

test("the edit is one Rust function with a name of its own", () => {
	const { name, text } = probe(1798000000000);
	assert.equal(name, "rrflow_dev_run_probe_1798000000000");
	assert.ok(text.endsWith(`fn ${name}() {}\n`));
});

test("a count is read from the engine's answer, and a refusal is kept as it is", () => {
	assert.equal(countOf({ rows: [{ n: { type: "unsigned", value: 615 } }], returned: 1 }), 615);
	assert.equal(countOf({ rows: [{ n: "22" }], returned: 1 }), 22);
	assert.equal(countOf({ rows: [], returned: 0 }).returned, 0);
	const refused = { refused: "RRD request timed out" };
	assert.equal(countOf(refused), refused);
});

test("the four paths are required and the minutes are a positive number", () => {
	const given = ["--app", "a", "--engine", "e", "--project", "p", "--output", "o"];
	assert.equal(parseArguments(given).minutes, 20);
	assert.equal(parseArguments([...given, "--minutes", "3"]).minutes, 3);
	assert.throws(() => parseArguments(given.slice(2)), /--app is required/);
	assert.throws(() => parseArguments([...given, "--minutes", "0"]), /positive/);
});
