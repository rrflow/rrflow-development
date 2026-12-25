import assert from "node:assert/strict";
import test from "node:test";
import { countOf, isPreviewTitle, parseArguments, settled } from "./app_run.mjs";

test("only a window that names itself a preview is driven", () => {
	assert.equal(isPreviewTitle("Connectome Preview"), true);
	assert.equal(isPreviewTitle("rrflow - Connectome Preview"), true);
	assert.equal(isPreviewTitle("Connectome"), false);
	assert.equal(isPreviewTitle("rrflow - Connectome"), false);
	assert.equal(isPreviewTitle(undefined), false);
});

test("reading has finished when the count held still over three looks", () => {
	assert.equal(settled([10, 20, 20]), false);
	assert.equal(settled([10, 20, 20, 20]), true);
	assert.equal(settled([0, 0, 0]), false);
	assert.equal(settled([{ refused: "x" }, { refused: "x" }, { refused: "x" }]), false);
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
